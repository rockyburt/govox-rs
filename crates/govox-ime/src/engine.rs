//! The engine object ibus-daemon drives, and the field state it learns from.
//!
//! An input method is told things no other part of govox can find out on
//! Wayland: where the caret is, what the document says around it, and what kind
//! of field has focus. All three arrive as unsolicited calls from the client,
//! on whatever task zbus dispatches them to, and are read later from the
//! dictation path — so they are cached in [`FieldState`] rather than fetched on
//! demand. `govox-py` reached the same conclusion for the same reason.

use std::collections::HashSet;
use std::sync::Mutex;

use govox_core::caret::caret_space_for_client;
use govox_core::domain::{CaretAnchor, CaretRect};
use zvariant::{OwnedObjectPath, Value};

use crate::variant::PreeditFocusMode;

/// The interface name of the engine object.
pub const ENGINE_INTERFACE: &str = "org.freedesktop.IBus.Engine";

/// `IBusInputPurpose`, resolved to a name.
///
/// Stored by name so that nothing outside this crate needs IBus's enums to make
/// sense of a field purpose — the correction pipeline takes a `&str`.
fn purpose_name(purpose: u32) -> String {
    match purpose {
        0 => "FREE_FORM",
        1 => "ALPHA",
        2 => "DIGITS",
        3 => "NUMBER",
        4 => "PHONE",
        5 => "URL",
        6 => "EMAIL",
        7 => "NAME",
        8 => "PASSWORD",
        9 => "PIN",
        10 => "TERMINAL",
        11 => "DATE",
        12 => "TIME",
        13 => "DATETIME",
        // A purpose this build does not know is still worth reporting: the
        // number is enough to look up, and dropping it would make a new IBus
        // release look like a client that reports nothing.
        other => return other.to_string(),
    }
    .to_owned()
}

/// `IBUS_KEY_Escape`, from `ibuskeysyms.h`. The X11 keysym, not a keycode.
const IBUS_KEY_ESCAPE: u32 = 0xff1b;

/// `IBUS_RELEASE_MASK`, bit 30 of the modifier state: this event is a release.
const IBUS_RELEASE_MASK: u32 = 1 << 30;

/// Keys that move the caret or submit, paired with how to re-issue them.
///
/// Every one has the same hazard: nothing enters the document until govox
/// commits, so a key that reaches the application first acts on text that is
/// not there yet. Enter lands the newline in front of the words; Home moves to
/// the start of a line the words have not joined; Tab leaves the field before
/// they arrive.
///
/// A **vetted list**, not a rule. Keys that merely type — letters, digits — have
/// no ordering problem worth consuming a keystroke over, and the right-hand
/// names are chord names `keycodes::KEYCODES` carries, so re-issuing cannot hit
/// the `ydotool key` silent-success path. Keysyms were read off the installed
/// IBus through its own typelib rather than recalled.
const FLUSH_KEYS: &[(u32, &str)] = &[
    // `IBUS_KEY_Return` and `IBUS_KEY_KP_Enter`, the two ways Enter arrives.
    (0xff0d, "enter"),
    (0xff8d, "enter"),
    (0xff09, "tab"),
    (0xff51, "left"),
    (0xff52, "up"),
    (0xff53, "right"),
    (0xff54, "down"),
    (0xff50, "home"),
    (0xff57, "end"),
    (0xff55, "pageup"),
    (0xff56, "pagedown"),
];

/// Shift, Control, Alt and Super, as IBus reports them in the state word.
///
/// A modified press is **never** consumed. Re-issuing it would have to rebuild
/// the chord, and losing a modifier is worse than the reordering this fixes:
/// `shift+left` re-issued as `left` silently drops a selection instead of
/// extending one, and `ctrl+home` becomes `home`. Passing the modified key
/// through leaves the rare reorder in place, which is the lesser fault.
const IBUS_MODIFIER_MASKS: u32 = 0x1 | 0x4 | 0x8 | 0x40;

/// `IBusInputHints.MULTILINE`, read off the installed IBus rather than guessed:
/// the hint word is a bitfield and the bit is not where a reader would assume.
const IBUS_INPUT_HINT_MULTILINE: u32 = 16384;

/// Everything the focused client has told us about its field.
///
/// Each entry describes **one** field and none is re-reported by a client that
/// has nothing to say, so [`FieldState::forget`] clears all of them together
/// when focus moves. Left standing they are read as facts about the *new*
/// field, and each fails differently: a stale caret sends the HUD to another
/// monitor (which is how this was found), stale surrounding text decides
/// wrongly whether an utterance continues a sentence, and a stale `TERMINAL`
/// lowercases the first word of ordinary prose.
#[derive(Debug, Default)]
pub struct FieldState {
    inner: Mutex<Inner>,
}

#[derive(Debug, Default)]
struct Inner {
    /// The object path of the engine currently receiving input.
    ///
    /// IBus creates one engine per input context through the factory, so
    /// "which one do I drive?" is answered by focus, not by construction order.
    active: Option<OwnedObjectPath>,
    caret: Option<CaretRect>,
    /// The IBus client name of the focused input context, from `FocusInId`.
    ///
    /// It decides which coordinate space `caret` is in — GNOME Shell reports
    /// logical pixels, an X11 client the X server's own — so it is per field
    /// like the caret and is forgotten with it.
    client: Option<String>,
    surrounding_before: Option<String>,
    purpose: Option<String>,
    /// The clients whose first caret has been logged at INFO.
    ///
    /// Per client rather than once per process: the two coordinate spaces
    /// arrive from different clients, so "does this desktop report carets"
    /// has a different answer for each, and a handful of clients is a handful
    /// of lines.
    caret_logged: HashSet<Option<String>>,
    surrounding_logged: bool,
    content_types_seen: HashSet<(u32, u32)>,
    /// Whether a dictation session is running, as the daemon last said.
    ///
    /// The engine consults this and nothing else before consuming a key: with
    /// no session there is nothing to stop, so Escape must reach the
    /// application untouched.
    session_active: bool,
    /// Told when the engine consumed a stop key.
    stop_tx: Option<tokio::sync::mpsc::UnboundedSender<()>>,
    /// Told when the engine consumed a key that needs the preedit committed
    /// first. Carries whether the field takes newlines.
    flush_tx: Option<tokio::sync::mpsc::UnboundedSender<(&'static str, bool)>>,
    /// Whether provisional text is currently on screen and uncommitted.
    ///
    /// The engine consumes Enter only when there is something to commit ahead
    /// of it; with an empty preedit the key has no ordering problem and must
    /// reach the application untouched.
    preedit_pending: bool,
    /// The hint word from the last `SetContentType`, and whether one arrived.
    ///
    /// Kept separate from `purpose` because a client may report a content type
    /// govox has no opinion about while still saying whether the field takes
    /// newlines. `None` means the client never told us, which is common and is
    /// **not** the same as "single line".
    hints: Option<u32>,
}

impl FieldState {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The engine object that currently has focus, if any.
    #[must_use]
    pub fn active(&self) -> Option<OwnedObjectPath> {
        self.lock().active.clone()
    }

    /// Where to report a consumed stop key, and the session state that decides
    /// whether one can be consumed at all.
    pub fn set_stop_channel(&self, tx: tokio::sync::mpsc::UnboundedSender<()>) {
        self.lock().stop_tx = Some(tx);
    }

    /// The daemon telling us a session started or ended.
    pub fn set_session_active(&self, active: bool) {
        self.lock().session_active = active;
    }

    /// Where to report a key that needs the preedit committed before it lands.
    pub fn set_flush_channel(&self, tx: tokio::sync::mpsc::UnboundedSender<(&'static str, bool)>) {
        self.lock().flush_tx = Some(tx);
    }

    /// Whether uncommitted provisional text is on screen.
    pub fn set_preedit_pending(&self, pending: bool) {
        self.lock().preedit_pending = pending;
    }

    /// Does the focused field take newlines?
    ///
    /// `None` when the client never sent a content type, which is the common
    /// case and means "unknown" rather than "single line" — the difference
    /// matters, because ending a session is not recoverable and continuing one
    /// is.
    #[must_use]
    pub fn is_multiline(&self) -> Option<bool> {
        self.lock()
            .hints
            .map(|hints| hints & IBUS_INPUT_HINT_MULTILINE != 0)
    }

    /// Consume this key as a flush, or decline it.
    ///
    /// Returns whether it was consumed. The same delivery guard as
    /// [`take_stop`](Self::take_stop): swallowing the key and then failing to
    /// commit would lose the keypress *and* leave the text uncommitted.
    fn take_flush(&self, key: Option<&'static str>) -> bool {
        let inner = self.lock();
        let (Some(chord), true, true) = (key, inner.session_active, inner.preedit_pending) else {
            return false;
        };
        let multiline = inner
            .hints
            .is_none_or(|hints| hints & IBUS_INPUT_HINT_MULTILINE != 0);
        match &inner.flush_tx {
            Some(tx) => tx.send((chord, multiline)).is_ok(),
            None => false,
        }
    }

    /// Consume this key as a stop, or decline it.
    ///
    /// Returns whether the key was consumed, which is what
    /// [`Engine::process_key_event`] hands back to IBus. Consuming is the whole
    /// point: it is the only path on which govox can stop a key reaching the
    /// application, which is what makes a *single* Escape safe here when the
    /// evdev path needs two.
    fn take_stop(&self, is_escape: bool) -> bool {
        let inner = self.lock();
        if !is_escape || !inner.session_active {
            return false;
        }
        match &inner.stop_tx {
            // Only consume if the request can actually be delivered. Swallowing
            // the key and then failing to stop would leave dictation running
            // *and* eat the Escape — the worst of both.
            Some(tx) => tx.send(()).is_ok(),
            None => false,
        }
    }

    /// What kind of field has focus, by name.
    #[must_use]
    pub fn purpose(&self) -> Option<String> {
        self.lock().purpose.clone()
    }

    /// The document text before the caret, as last pushed by the client.
    #[must_use]
    pub fn surrounding_before(&self) -> Option<String> {
        self.lock().surrounding_before.clone()
    }

    /// The caret rectangle in screen coordinates, as last reported.
    #[must_use]
    pub fn caret(&self) -> Option<CaretRect> {
        self.lock().caret
    }

    /// The caret with the coordinate space its client reports in.
    ///
    /// Read under one lock, so the rectangle and the client it is attributed
    /// to always come from the same focus.
    #[must_use]
    pub fn caret_anchor(&self) -> Option<CaretAnchor> {
        let inner = self.lock();
        inner.caret.map(|rect| CaretAnchor {
            rect,
            space: caret_space_for_client(inner.client.as_deref()),
        })
    }

    fn set_client(&self, client: &str) {
        let changed = {
            let mut inner = self.lock();
            let changed = inner.client.as_deref() != Some(client);
            inner.client = Some(client.to_owned());
            changed
        };
        if changed {
            // DEBUG, like the caret itself: which client owns the field is the
            // other half of "why is the card in the wrong place".
            tracing::debug!(client, space = ?caret_space_for_client(Some(client)), "IBus client focused");
        }
    }

    fn set_active(&self, path: &OwnedObjectPath) {
        self.lock().active = Some(path.clone());
    }

    /// Drop everything the previous focused field told us.
    fn forget(&self) {
        let mut inner = self.lock();
        inner.caret = None;
        inner.client = None;
        inner.surrounding_before = None;
        inner.purpose = None;
    }

    fn set_caret(&self, rect: CaretRect) {
        let (first, client) = {
            let mut inner = self.lock();
            inner.caret = Some(rect);
            let client = inner.client.clone();
            let first = inner.caret_logged.insert(client.clone());
            (first, client)
        };
        let space = caret_space_for_client(client.as_deref());
        if first {
            // Once per client at INFO: whether a client reports a usable caret
            // decides if the HUD can follow it, and both that and the space it
            // reports in vary by toolkit. Logging the first makes each
            // answerable from a log.
            tracing::info!(
                ?rect,
                client = client.as_deref().unwrap_or("<unnamed>"),
                ?space,
                "IBus reported a caret location"
            );
        } else {
            // The rest at DEBUG. The INFO line answers "does this desktop
            // report carets at all", not "does *this application* report one
            // that matches where the caret visibly is" — and clients disagree.
            // A misplaced HUD needs the rectangle the app actually sent.
            tracing::debug!(?rect, ?space, "IBus caret location");
        }
    }

    fn set_surrounding_before(&self, text: Option<String>) {
        let first = {
            let mut inner = self.lock();
            let first = !inner.surrounding_logged && text.is_some();
            inner.surrounding_before = text;
            if first {
                inner.surrounding_logged = true;
            }
            first
        };
        if first {
            tracing::info!("IBus client provides surrounding text; continuation is context-aware");
        }
    }

    fn set_content_type(&self, purpose: u32, hints: u32) {
        let name = purpose_name(purpose);
        let first = {
            let mut inner = self.lock();
            inner.purpose = Some(name.clone());
            inner.hints = Some(hints);
            inner.content_types_seen.insert((purpose, hints))
        };
        if first {
            // One line per distinct combination, so moving between a URL bar, a
            // terminal and a text area produces a short readable inventory
            // rather than a flood.
            tracing::info!(purpose = %name, hints, "IBus content type");
        }
    }

    /// A poisoned lock here means a panic while holding purely descriptive
    /// state. Recovering it keeps dictation working, which is strictly better
    /// than propagating the panic into the D-Bus dispatch task.
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// One engine, as ibus-daemon sees it.
///
/// Every method here runs on a zbus dispatch task and must return promptly:
/// while this engine is active it sits between the user's keyboard and their
/// application.
pub struct Engine {
    pub(crate) state: std::sync::Arc<FieldState>,
    pub(crate) path: OwnedObjectPath,
    /// The IBus client of the input context this engine serves.
    ///
    /// ibus-daemon creates one engine per input context, so this never
    /// changes once known — but it arrives only with `FocusInId`, and the
    /// daemon's order is `FocusInId` *then* `Enable`, whose reset would
    /// otherwise discard it. Kept here and re-published after each reset.
    pub(crate) client: Mutex<Option<String>>,
}

impl Engine {
    /// Publish this engine's client, if known, as the focused field's.
    fn publish_client(&self) {
        let client = self
            .client
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        if let Some(client) = client {
            self.state.set_client(&client);
        }
    }
}

#[zbus::interface(name = "org.freedesktop.IBus.Engine")]
impl Engine {
    /// Pass every key straight through, except a single Escape that ends a
    /// running session.
    ///
    /// An active input method sees every keystroke in the focused field. That
    /// is inherent to being one, and it is a surface govox does not otherwise
    /// have — so this **never logs, counts by key, or retains anything**. Do
    /// not add telemetry here; whatever the question is, this is not the place
    /// to answer it. The one comparison below is against a single constant, it
    /// records nothing about the key, and every other key returns on the same
    /// line it always did.
    ///
    /// Why this is the exception: consuming is the only way to stop a key
    /// reaching the application, which is what lets a *single* Escape end
    /// dictation here — the evdev path cannot swallow, so it needs a double
    /// tap. The cost is that Escape behaves differently between an IBus-routed
    /// field and one that ignores IBus; that is documented rather than hidden,
    /// because the alternative is a stop key that sometimes leaks through.
    fn process_key_event(&self, keyval: u32, _keycode: u32, state: u32) -> bool {
        // Presses only. A release carries IBUS_RELEASE_MASK, and consuming it
        // as well would send a second stop for one keypress.
        if state & IBUS_RELEASE_MASK != 0 {
            return false;
        }
        if self.state.take_stop(keyval == IBUS_KEY_ESCAPE) {
            return true;
        }
        // A modified press is passed through rather than rebuilt; see the mask.
        if state & IBUS_MODIFIER_MASKS != 0 {
            return false;
        }
        // Consumed only to be re-issued *after* the commit. Left to pass
        // through, these act on text that has not landed yet.
        let key = FLUSH_KEYS
            .iter()
            .find(|(sym, _)| *sym == keyval)
            .map(|(_, chord)| *chord);
        self.state.take_flush(key)
    }

    /// The client telling us where the caret is, in screen coordinates.
    ///
    /// Coverage is not guaranteed: a client that never reports, or reports
    /// zeroes, leaves the HUD where it was. The daemon treats this as a hint
    /// and keeps the screen corner as its fallback.
    fn set_cursor_location(&self, x: i32, y: i32, w: i32, h: i32) {
        self.state.set_caret((x, y, w, h));
    }

    /// Focus arrived. Reset here as well as in `FocusOut`, because `FocusOut`
    /// is not guaranteed: IBus has several focus vfunc generations and a client
    /// may only ever drive one of them. `FocusIn` is the one observed to
    /// arrive, and it is also the safer place — it runs before the new client
    /// reports anything, so nothing it sends is thrown away.
    fn focus_in(&self) {
        self.state.forget();
        self.state.set_active(&self.path);
        self.publish_client();
    }

    /// The modern focus call, carrying the input context that took focus.
    ///
    /// The client name is kept: it says which coordinate space the caret this
    /// client reports next will be in.
    fn focus_in_id(&self, _object_path: &str, client: &str) {
        *self
            .client
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(client.to_owned());
        self.focus_in();
    }

    fn focus_out(&self) {
        self.state.forget();
    }

    fn focus_out_id(&self, _object_path: &str) {
        self.state.forget();
    }

    fn enable(&self) {
        self.state.forget();
        self.state.set_active(&self.path);
        self.publish_client();
    }

    fn disable(&self) {
        self.state.forget();
    }

    fn reset(&self) {}

    /// The client pushing the document text around the caret.
    ///
    /// Only the part **before** the caret is kept. That is all the sentence
    /// logic needs, and keeping less of the user's document than necessary is
    /// the right default for something that sees everything they type.
    ///
    /// `cursor_pos` is a character offset, as every IBus offset is.
    fn set_surrounding_text(&self, text: Value<'_>, cursor_pos: u32, _anchor_pos: u32) {
        let Some(full) = ibus_text_body(&text) else {
            tracing::debug!("unreadable surrounding text");
            return;
        };
        let caret = cursor_pos as usize;
        let before: String = full.chars().take(caret).collect();
        self.state.set_surrounding_before(Some(before));
    }

    /// What the daemon does with the keys we decline. govox needs none of them.
    fn set_capabilities(&self, _caps: u32) {}

    fn page_up(&self) {}
    fn page_down(&self) {}
    fn cursor_up(&self) {}
    fn cursor_down(&self) {}
    fn candidate_clicked(&self, _index: u32, _button: u32, _state: u32) {}
    fn property_activate(&self, _name: &str, _state: u32) {}
    fn property_show(&self, _name: &str) {}
    fn property_hide(&self, _name: &str) {}

    /// The client describing what kind of field has focus.
    ///
    /// On the wire this is a **write-only property**, not a method — libibus's
    /// `do_set_content_type` vfunc is a local convenience over a property set,
    /// which is not something the Python could have revealed.
    ///
    /// Read by the correction pipeline, which stands the prose rules down
    /// outside ordinary writing: a trailing full stop breaks a URL and a
    /// capital breaks a shell command.
    #[zbus(property, name = "ContentType")]
    fn set_content_type(&self, value: (u32, u32)) {
        let (purpose, hints) = value;
        self.state.set_content_type(purpose, hints);
    }

    /// Tell the daemon this engine understands the id-carrying focus calls.
    ///
    /// A **bare** boolean, `b`, although libibus's introspection XML declares
    /// `(b)`. ibus-daemon reads it with `Properties.Get` and unpacks the value
    /// with `g_variant_get_boolean` (`bus/engineproxy.c`,
    /// `_get_has_focus_id_cb`), which is what libibus's own getter returns. A
    /// one-tuple went out as the struct `(b)`, read as false, so ibus-daemon
    /// sent the id-less `FocusIn` and govox never learned the client — which
    /// is what decides a caret's coordinate space. ibus-daemon caches the
    /// answer per engine name until it restarts.
    #[zbus(property, name = "FocusId")]
    fn focus_id(&self) -> bool {
        true
    }

    /// Ask clients to push surrounding text. They only do so when asked.
    ///
    /// A **bare** boolean, for the reason given on [`Self::focus_id`]:
    /// ibus-daemon reads this with `Properties.Get` and unpacks the value with
    /// `g_variant_get_boolean` (`bus/engineproxy.c`,
    /// `_get_active_surrounding_text_cb`). The one-tuple this used to return
    /// went out as the struct `(b)` and read as false, so ibus-daemon never
    /// emitted `RequireSurroundingText` for govox, and clients pushed
    /// surrounding text only when they chose to. Cached per engine name by
    /// ibus-daemon until it restarts.
    #[zbus(property, name = "ActiveSurroundingText")]
    fn active_surrounding_text(&self) -> bool {
        true
    }
}

/// The text out of an `IBusText` variant, `(sa{sv}sv)`.
///
/// Returns `None` for anything that is not one, which is the honest answer to a
/// client sending something unexpected — the alternative is guessing at the
/// user's document contents.
fn ibus_text_body(value: &Value<'_>) -> Option<String> {
    let inner = match value {
        Value::Value(boxed) => boxed.as_ref(),
        other => other,
    };
    let Value::Structure(fields) = inner else {
        return None;
    };
    let fields = fields.fields();
    // 0: the "IBusText" tag, 1: attachments, 2: the string, 3: attributes.
    <&str>::try_from(fields.get(2)?).ok().map(ToOwned::to_owned)
}

/// The arguments of an `UpdatePreeditText` signal.
///
/// The signal is `(v, u, b, u)`: text, caret, visible, **mode**. libibus offers
/// `update_preedit_text()` and `update_preedit_text_with_mode()` as two calls,
/// but there is only one signal and the mode is never optional on the wire —
/// which is the strongest possible form of the guarantee the type
/// [`PreeditFocusMode`] exists to give.
#[must_use]
pub fn preedit_args(text: &str, visible: bool) -> (Value<'static>, u32, bool, u32) {
    let caret = u32::try_from(text.chars().count()).unwrap_or(u32::MAX);
    (
        crate::variant::text(text),
        caret,
        visible,
        PreeditFocusMode::CLEAR.as_u32(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn purposes_are_reported_by_name_and_unknown_ones_by_number() {
        assert_eq!(purpose_name(0), "FREE_FORM");
        assert_eq!(purpose_name(5), "URL");
        assert_eq!(purpose_name(10), "TERMINAL");
        // A purpose added by a future IBus is still worth reporting.
        assert_eq!(purpose_name(99), "99");
    }

    #[test]
    fn a_caret_carries_the_space_of_the_client_that_reported_it() {
        use govox_core::domain::CaretSpace;
        let state = FieldState::new();
        // The caret logged on 2026-12-16 from work Claude Desktop under X11.
        state.set_client("gtk3-im:claude-desktop");
        state.set_caret((9264, 2906, 0, 36));
        assert_eq!(state.caret_anchor().map(|a| a.space), Some(CaretSpace::X11));

        state.forget();
        state.set_client("gnome-shell");
        state.set_caret((746, 1263, 10, 22));
        assert_eq!(
            state.caret_anchor().map(|a| a.space),
            Some(CaretSpace::Logical)
        );
    }

    #[test]
    fn the_capability_properties_are_bare_booleans() {
        // ibus-daemon unpacks both with `g_variant_get_boolean`. A one-tuple
        // compiles, serialises as the struct `(b)`, and reads as false with
        // nothing logged on either side — so the shape is pinned here, where
        // a regression fails to compile rather than silently switching the
        // capability off.
        let _: fn(&Engine) -> bool = Engine::focus_id;
        let _: fn(&Engine) -> bool = Engine::active_surrounding_text;
    }

    #[test]
    fn the_client_survives_the_enable_that_follows_focus() {
        use govox_core::domain::CaretSpace;
        // ibus-daemon's order on an engine switch, observed 2026-12-16:
        // `FocusInId` with the client, then `Enable`, whose reset must not
        // discard the client it was just told.
        let state = std::sync::Arc::new(FieldState::new());
        let engine = Engine {
            state: std::sync::Arc::clone(&state),
            path: OwnedObjectPath::try_from("/org/freedesktop/IBus/Engine/govox/1").unwrap(),
            client: Mutex::new(None),
        };
        engine.focus_in_id(
            "/org/freedesktop/IBus/InputContext_3",
            "gtk3-im:google-chrome-stable",
        );
        engine.enable();
        state.set_caret((3478, 2694, 0, 40));
        assert_eq!(state.caret_anchor().map(|a| a.space), Some(CaretSpace::X11));

        // And a later id-less focus on the same context keeps it too.
        engine.focus_out();
        engine.focus_in();
        state.set_caret((3478, 2694, 0, 40));
        assert_eq!(state.caret_anchor().map(|a| a.space), Some(CaretSpace::X11));
    }

    #[test]
    fn a_forgotten_client_does_not_label_the_next_fields_caret() {
        use govox_core::domain::CaretSpace;
        let state = FieldState::new();
        state.set_client("gtk3-im:google-chrome-stable");
        state.forget();
        // Focus arrived through the id-less call, so no client was named.
        state.set_caret((746, 1263, 10, 22));
        assert_eq!(
            state.caret_anchor().map(|a| a.space),
            Some(CaretSpace::Logical)
        );
    }

    #[test]
    fn focus_clears_every_cache_together() {
        let state = FieldState::new();
        state.set_caret((1, 2, 3, 4));
        state.set_surrounding_before(Some("hello".into()));
        state.set_content_type(10, 0);
        assert_eq!(state.purpose().as_deref(), Some("TERMINAL"));

        state.forget();

        // All three, not just the caret: a purpose left standing lowercases the
        // first word of prose in the *next* field.
        assert_eq!(state.caret(), None);
        assert_eq!(state.surrounding_before(), None);
        assert_eq!(state.purpose(), None);
    }

    #[test]
    fn only_the_text_before_the_caret_is_kept_and_it_is_counted_in_characters() {
        let value = crate::variant::text("café au lait");
        let body = ibus_text_body(&value).expect("an IBusText carries its string");
        assert_eq!(body, "café au lait");
        // Character 6 of "café au lait" is "café a"; byte 6 would split the é.
        let before: String = body.chars().take(6).collect();
        assert_eq!(before, "café a");
    }

    #[test]
    fn a_variant_that_is_not_an_ibus_text_is_declined_rather_than_guessed_at() {
        assert_eq!(ibus_text_body(&Value::new(42_u32)), None);
        assert_eq!(ibus_text_body(&Value::new("bare string")), None);
    }

    #[test]
    fn preedit_always_carries_the_clearing_mode() {
        // There is one signal and the mode is a required argument, so this is
        // the only shape a preedit update can take.
        let (_, caret, visible, mode) = preedit_args("café", true);
        assert_eq!(caret, 4, "the caret sits after the last character");
        assert!(visible);
        assert_eq!(mode, PreeditFocusMode::CLEAR.as_u32());
    }

    #[test]
    fn clearing_sends_an_empty_invisible_preedit() {
        let (_, caret, visible, mode) = preedit_args("", false);
        assert_eq!(caret, 0);
        assert!(!visible);
        assert_eq!(mode, PreeditFocusMode::CLEAR.as_u32());
    }

    #[test]
    fn escape_is_consumed_only_while_a_session_runs() {
        let state = FieldState::new();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        state.set_stop_channel(tx);

        // Idle: the application must get its Escape.
        assert!(!state.take_stop(true));
        assert!(rx.try_recv().is_err());

        state.set_session_active(true);
        assert!(state.take_stop(true), "consumed while listening");
        assert!(rx.try_recv().is_ok(), "and the stop was delivered");

        state.set_session_active(false);
        assert!(!state.take_stop(true));
    }

    #[test]
    fn every_other_key_passes_through() {
        let state = FieldState::new();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        state.set_stop_channel(tx);
        state.set_session_active(true);
        assert!(!state.take_stop(false));
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn nothing_is_consumed_without_somewhere_to_report_it() {
        // Swallowing the key and then failing to stop would leave dictation
        // running and eat the Escape — the worst of both.
        let state = FieldState::new();
        state.set_session_active(true);
        assert!(!state.take_stop(true));
    }

    #[test]
    fn a_dropped_receiver_stops_consuming() {
        let state = FieldState::new();
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        state.set_stop_channel(tx);
        state.set_session_active(true);
        drop(rx);
        assert!(!state.take_stop(true));
    }

    #[test]
    fn enter_is_consumed_only_with_something_to_commit_first() {
        let state = FieldState::new();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        state.set_flush_channel(tx);
        state.set_session_active(true);

        // Nothing provisional: the key has no ordering problem, so it passes.
        assert!(!state.take_flush(Some("enter")));
        assert!(rx.try_recv().is_err());

        state.set_preedit_pending(true);
        assert!(
            state.take_flush(Some("enter")),
            "consumed with a pending preedit"
        );
        assert!(rx.try_recv().is_ok());

        // A key that is not on the list is never consumed.
        state.set_preedit_pending(true);
        assert!(!state.take_flush(None));

        // And not while idle, however much preedit is showing.
        state.set_session_active(false);
        assert!(!state.take_flush(Some("enter")));
    }

    #[test]
    fn the_flush_reports_whether_the_field_takes_newlines() {
        let state = FieldState::new();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        state.set_flush_channel(tx);
        state.set_session_active(true);
        state.set_preedit_pending(true);

        // Unknown counts as multi-line: continuing a session is recoverable.
        assert_eq!(state.is_multiline(), None);
        assert!(state.take_flush(Some("enter")));
        assert!(rx.try_recv().unwrap().1, "multi-line");

        state.set_content_type(0, IBUS_INPUT_HINT_MULTILINE);
        assert_eq!(state.is_multiline(), Some(true));
        state.set_preedit_pending(true);
        assert!(state.take_flush(Some("enter")));
        assert!(rx.try_recv().unwrap().1, "multi-line");

        // A content type that reports hints without the multiline bit.
        state.set_content_type(0, 1);
        assert_eq!(state.is_multiline(), Some(false));
        state.set_preedit_pending(true);
        assert!(state.take_flush(Some("enter")));
        assert!(!rx.try_recv().unwrap().1, "single-line");
    }

    #[test]
    fn the_multiline_bit_is_the_one_ibus_actually_uses() {
        // Read off the installed IBus rather than assumed; a wrong bit here
        // would end sessions in text areas and continue them in search boxes.
        assert_eq!(IBUS_INPUT_HINT_MULTILINE, 1 << 14);
    }

    #[test]
    fn the_flush_carries_the_chord_to_re_issue() {
        let state = FieldState::new();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        state.set_flush_channel(tx);
        state.set_session_active(true);
        for chord in ["tab", "home", "end", "left", "pagedown"] {
            state.set_preedit_pending(true);
            assert!(state.take_flush(Some(chord)), "{chord}");
            assert_eq!(rx.try_recv().unwrap().0, chord);
        }
    }

    #[test]
    fn every_flush_key_re_issues_as_a_translatable_chord() {
        // Re-issuing goes through the same keycode table `press <key>` uses, so
        // a chord name that is not in it would take the ydotool silent-success
        // path and lose the keypress entirely.
        for (keysym, chord) in FLUSH_KEYS {
            assert!(
                govox_core::keycodes::parse_chord(chord).is_ok(),
                "{keysym:#x} → {chord:?} is not translatable"
            );
        }
    }

    #[test]
    fn the_keysyms_are_the_ones_ibus_sends() {
        // Read off the installed IBus rather than recalled; a wrong keysym here
        // consumes the wrong key or silently fails to consume the right one.
        for (name, keysym) in [
            ("Return", 0xff0d),
            ("KP_Enter", 0xff8d),
            ("Tab", 0xff09),
            ("Home", 0xff50),
            ("Left", 0xff51),
            ("Up", 0xff52),
            ("Right", 0xff53),
            ("Down", 0xff54),
            ("Page_Up", 0xff55),
            ("Page_Down", 0xff56),
            ("End", 0xff57),
        ] {
            assert!(
                FLUSH_KEYS.iter().any(|(sym, _)| *sym == keysym),
                "{name} ({keysym:#x}) missing from the flush table"
            );
        }
        assert_eq!(IBUS_KEY_ESCAPE, 0xff1b);
        assert_eq!(IBUS_RELEASE_MASK, 0x4000_0000);
        // Shift, Control, Alt, Super.
        assert_eq!(IBUS_MODIFIER_MASKS, 0x1 | 0x4 | 0x8 | 0x40);
    }
}
