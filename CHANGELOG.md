# Changelog

Notable changes to govox, in [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
form. This project follows [semantic versioning](https://semver.org/spec/v2.0.0.html);
before 1.0.0, minor versions may change behaviour.

## [Unreleased]

### Fixed

- **IBus now asks clients for surrounding text on govox's behalf.** The engine's
  `ActiveSurroundingText` property was answered as the struct `(b)`, which ibus-daemon reads as
  false, so clients sent the text before the caret only when they chose to. It is now a bare
  boolean. **This changes typed output:** sentence continuation and capitalisation now see
  context from the input method in more applications, in preference to the AT-SPI read. Run
  `ibus restart` once after upgrading. See "`ActiveSurroundingText` answered as a one-tuple" in
  `docs/parity.md`.

- **The overlay follows the caret in X11 apps on a fractionally scaled GNOME desktop.** Since the
  Nov 2 scaling fix every caret was multiplied by the XWayland factor, but only native Wayland
  clients (through GNOME Shell) report logical pixels; X11 clients such as Chrome or Claude
  Desktop forced onto X11 report in the X server's own, already-scaled space. Their carets were
  doubled off every monitor and the card stayed in its corner. The space is now taken from the
  IBus client name and sent to the helper as `anchor x y w h x11`; logical carets are unchanged
  on the wire. See "Every caret treated as logical" in `docs/parity.md`.

- **IBus now sends govox the id-carrying focus call.** The engine's `FocusId` property was
  answered as the struct `(b)`, which ibus-daemon reads as false, so govox only ever received
  the id-less `FocusIn` and never the client name the overlay fix above depends on. It is now a
  bare boolean. ibus-daemon caches the answer per engine name, so run `ibus restart` once after
  upgrading. `ActiveSurroundingText` has the same defect and is left for a separate change,
  since fixing it changes what gets typed. See "`FocusId` answered as a one-tuple".

### Security

- **`url` updated to 2.5.9, closing RUSTSEC-2026-0592** (stack overflow in `Url::origin()` on
  nested `blob:` URLs). It reaches govox through `hf-hub` and `reqwest` on the model-download
  path. A lockfile-only change. The same audit run raised two informational advisories, now
  accepted with the reason recorded beside the flag in CI: `chrono` (RUSTSEC-2026-0543) and
  `humantime` (-0542) are unmaintained, and both come only from `hf-hub`'s Xet client, whose
  latest release still needs them.

- **`async-executor` updated to 1.14.1, replacing the yanked 1.14.0.** The nightly audit had
  failed on it since 2026-11-03. It reaches govox through `zbus` (`govox-a11y`,
  `govox-daemon`, `govox-ime`, `govox-ui`). A lockfile-only change.

- **Dependencies refreshed, closing 12 advisories the audit job had been failing on since
  2026-09-12.** A lockfile-only `cargo update`: `quinn-proto` 0.11.19 (RUSTSEC-2026-0338 to
  -0342), `rustls` 0.23.46 (-0285, -0346, -0348, -0349), `rustls-webpki` (-0382),
  `webpki-root-certs` (-0383) and `rtrb` (-0274), plus a yanked `chacha20` and an unsound
  `tokio` the job also denies. Most reach govox through `hf-hub` on the model-download path.
  `whisper-rs` did not move, and the correction golden corpus is unchanged.

  Three informational advisories are accepted rather than fixed, and CI now ignores them with
  the reason recorded beside the flag: `zvariant`, `zvariant_derive` and `zbus_names` are
  unmaintained because upstream folded them into `zbus` 6.0. govox cannot take that yet —
  `atspi`, `ksni` and `notify-rust`, each at its latest release, still require `zbus` 5.
  Revisit when `atspi` publishes a `zbus` 6 release.

- **`h2` updated to 0.4.19, closing RUSTSEC-2026-0258** ("unbounded empty DATA frames",
  published 2026-08-17). It reaches govox through `govox-asr` -> `hf-hub` -> `hyper`, which is
  the model-download path. A lockfile-only change.

- **CI now audits dependencies, nightly and on every push.** A new `dependency-audit` job runs
  `cargo audit --deny warnings`, so an unmaintained crate fails the build as loudly as a CVE
  does. The advisory above had been sitting in `Cargo.lock` for a week with nothing to report
  it; that is the gap this closes. One documented exception, `RUSTSEC-2026-0192` (`ttf-parser`
  unmaintained, via `govox-overlay` -> `fontdue`), which has no patched version and would need
  the rasterizer replaced.

### Changed

- **Preedit dictation is on by default.** `[ime] enabled` now defaults to `true`, so
  dictation appears as underlined provisional text in the focused field and commits in one
  insertion when you stop — the mode `docs/guides/optimal-setup.md` calls optimal, which
  until now you only got by finding the setting and switching it on.

  It reaches Chrome, which AT-SPI reports as readable but not writable; nothing enters the
  document until the commit, so a revision costs nothing and an aborted session leaves no
  trace; a single Escape ends a session where the evdev path needs a double tap; and it
  needs no root `ydotoold` and no udev rule.

  **Nothing breaks without IBus.** A missing daemon, or one whose bus will not answer, logs
  `continuing without preedit dictation` and falls back to keystroke injection — the same
  degrade as the tray, the chime and field reading. To pin the old behaviour, set
  `[ime] enabled = false`. Install with
  `sudo apt install python3-gi gir1.2-ibus-1.0`.

  The two `[editing]` opt-ins stay off: `command_mode` can discard an utterance you meant
  to dictate, and `read_focused_field` can only turn a command that would have run into one
  that refuses. Both fail towards losing work; this one fails towards doing nothing.

### Added

- **The overlay says when it is catching up.** While a streaming decode runs, the daemon's
  frame loop is held, so the level meter used to freeze mid-sentence and the HUD looked hung.
  It now shows a band sweeping the meter (a travelling ripple in the compact pill) for any
  decode longer than 120 ms, then returns to the live level. The protocol gains `busy 1` /
  `busy 0`; older helpers ignore it. The helper also draws between commands when a backlog
  arrives, instead of handling all of it first, which removes a second short stall right
  after each decode. Decoding off the frame loop, so the meter keeps moving too, is a
  separate change.

- **Dictation can be controlled over D-Bus.** govox claims `io.github.rockyburt.Govox` on the
  session bus and serves `Start`, `Stop` and `Toggle` at `/io/github/rockyburt/Govox`
  (interface `io.github.rockyburt.Govox.Dictation`), each returning whether it is listening
  afterwards, plus a read-only `Listening` property.

  Until now the only way in was the activation gesture, and a program cannot perform it
  reliably. A double tap synthesized with `ydotool` does reach the evdev reader, but the
  window is measured on the event loop, which a streaming decode stalls — so a stop sent
  mid-dictation was the request most likely to land late and be read as the first tap of a
  new pair. A method call is queued instead: late at worst, never lost. A requested stop
  commits, like the overlay's button. If the name is already taken govox logs it and runs
  without the interface, as it does without an input method.

- **Bias terms can be scoped to the focused window.** `[[dictionary.bias_group]]` takes a
  `while_using` pattern — the same window-label matching `feedback.app_rules` uses — and
  contributes its terms only while that window has focus.

  The bias prompt is capped at `bias_prompt_token_budget` words and truncates in list order
  without saying so, which means one flat list cannot hold the vocabulary of several
  projects: growing it past the cap degrades recognition invisibly. A group spends the
  budget on whatever is actually in front of you. The always-on `bias` list is still
  emitted first, because position is priority under that truncation.

- **The bias list can discover itself from the machine.** `[dictionary.discover]` enumerates
  the words that change too often to keep typing out: repository names and their GitHub org,
  the words inside live branch names, the hostname, `~/.ssh/config` hosts, systemd user
  units and capture device names.

  ```toml
  [dictionary.discover]
  repo_roots = ["~/dev/*/repos"]
  ```

  A hand-written list is correct on the day it is written and decays silently from then on —
  a missing bias term reads as the model being wrong, not as a stale config. Each source is
  a provider that enumerates and nothing more, in the shape of a bash completion function;
  what to keep is decided in one place afterwards. Repositories are ordered by when `HEAD`
  last moved, so when the budget runs out it is the checkout you are in today that survives,
  and a branch contributes its words rather than its slug — `feature/rentals-dashboard`
  becomes "rentals" and "dashboard", because nobody dictates the slug.

  Anything written by hand outranks anything found, and terms that do not fit the budget are
  named in the log instead of vanishing. Discovery re-runs when a repository is cloned or a
  branch checked out, silently — nobody checks out a branch in order to be notified about
  it. `.git` is read directly, so no `git` binary is required. A malformed
  `[dictionary.discover]` refuses to start; a missing root or an absent ssh config does not.

- **Discovery now generates replacement rules for joined repository names.** A checkout
  called `RentalsCa` came back from dictation as "Rentals-CA" however heavily the term was
  biased, because bias decides which words are decoded and cannot make Whisper join two of
  them. Discovery now derives `rentals ca → RentalsCa` from the directory listing, which is
  the only thing that knows "rentals API" is `Rentals-API` here while "rentals CA" is
  `RentalsCa`.

  Only names that are already joined qualify. One carrying its own separator can be
  produced unaided, and generating a rule for it is where the harm is — `Rentals-DO` would
  rewrite the ordinary phrase "rentals do". A joined name whose parts are all function
  words (`DoIt`) is refused for the same reason. Hand-written rules always win, and what
  was generated is listed under **About → Replacements discovered**.

- **The accuracy corpus now covers programming vocabulary.** 13 clips over Rust and
  JavaScript — `serde`/`tokio`, `impl`/`mut`, `useState`/`useEffect`, `npm`, `async`/`await`
  — plus spoken-symbol identifier shapes like `parse_chord`, `main.rs` and `--all-targets`.
  The corpus had none, so "does Whisper handle code vocabulary" was a question it could not
  answer either way.

  Unlike the existing 29 clips, which are a logbook of observed failures each with a
  dictionary rule, these are a hypothesis with no rules attached: the first run measures the
  recogniser unaided. They are unrecorded until you read them aloud.

### Fixed

- **Preedit no longer switches itself off because a stale IBus file's pid was reused.** Bus
  discovery trusted any `IBUS_DAEMON_PID` that was alive. A year-old `-unix-1` file on the P1
  named a pid that now belonged to another process, it sorted ahead of the live
  `-unix-wayland-0`, and govox connected to a socket that had gone, logged "continuing
  without preedit dictation" and typed finished text at the end of each utterance for eleven
  days. A candidate must now name a process whose `comm` is `ibus-daemon`, a `unix:path=`
  socket must still exist, and the file for this session's `WAYLAND_DISPLAY` or `DISPLAY` is
  tried first.

- **Command, spelling and sleep modes now reach the tray and overlay.** The pipeline's
  announcer wrapper never forwarded `mode`, so the daemon's mode changes were dropped before
  they reached either surface. A test now calls every announcer method through the wrapper.

- **"rentals, do …" no longer comes out as "Rentals-DO …".** Discovery was putting repository
  and command names like `Rentals-DO` into the recogniser's prompt, and Whisper copied the
  exact string whenever it heard the two words together. A discovered name that joins a
  function word ("do", "my", "for", …) to another word is now kept out of the prompt at any
  budget, and the log names each one. Bias it by hand if you do want it.

- **A dictionary rule no longer lowercases the start of a sentence.** A rule such as
  `sim link` -> `symlink` turned "Sim links are broken." into "symlinks are broken.", because the
  dictionary runs after capitalisation. A lowercase replacement now keeps the capital when it opens a
  sentence; mid-sentence it is inserted as written, and a replacement with casing of its own
  ("Jira") is never altered.

- **A spoken "hehe" is no longer reduced to "he".** Whisper often writes it as "he he", and the
  repeated-word stage collapsed that as a stutter. A run of "he" that closes a clause — followed by
  punctuation or the end of the utterance — is now kept, so a dictionary rule can turn it into
  `hehe`; "he he went home" still collapses. See `docs/parity.md`.

- **The live preview stops flickering a full stop.** While you speak, the underlined text
  no longer ends in `.`, `?` or `!`: mid-sentence that mark is a guess that you have
  finished, Whisper makes it at every pause, and the next decode took it back — a full stop
  appearing and vanishing at every breath. The committed text keeps its punctuation, so the
  mark now appears once, when you stop.

- **A dictated long flag keeps its space.** "cargo clippy hyphen hyphen all hyphen targets"
  came out `cargo clippy--all-targets`, the flag glued to the command; it is now
  `cargo clippy --all-targets`. "dash dash" works the same way, an utterance can now *open*
  with one (in a terminal, `"dash dash help"` is `--help`, where it used to render a single
  hyphen; prose sentence-cases it as `--Help`, as it does any other leading mark), and "the
  dash dash flag" stays prose instead of becoming `the dash -flag`. The same fix applies to
  "forward slash", which lost its first word at the start of an utterance (`forward/usr`)
  and when said twice (`hello/forward/world`, now `hello//world`). One trade: `--` dictated
  as a typewriter em dash in prose now arrives with a space before it.

- **`tools/dev-restart.sh` refuses when the unit runs a different binary than it built.** The
  installed `govox-rs-dev.service` names a path, and `.cargo/config.toml` decides where cargo
  builds; when they disagree the unit relaunches whatever older binary is left on disk while
  every check passes. That is how a daemon ran an 08-19 build for hours — and showed a
  long-fixed notification panic on every reload — while the script reported the current
  version. It now compares the restarted process with the binary it built and names both
  paths. `packaging/README.md` says how to point the unit at a relocated target directory.

- **Hand-written bias terms reach the recogniser again.** With `[dictionary.discover]`
  switched on, none of the terms in your `bias` list had been biasing recognition — a
  word like "Jira" came out as "jurr", "juror" or "jurid" however long it had been listed.

  The prompt budget was counted in words, but whisper.cpp counts tokens, and discovered
  names such as `Rentals-Deploy-Envs` or `govox_blue` are several tokens each. A list that
  looked like 110 of 180 words was 311 tokens, and whisper.cpp reads only the last 223 of
  a prompt: it drops the front without a warning, and the front is where your hand-written
  terms go. The decode still succeeded, so nothing looked wrong.

  The budget is now planned in the loaded model's own tokens, so the hand-written terms
  always fit and it is discovered terms that give way. Expect the existing overflow warning
  to start naming dropped discovered terms — it could never fire before, which was the same
  bug. To keep more of them, raise `[recognition] bias_prompt_token_budget` towards its
  real ceiling of 219; a value past that is capped, with a warning, because an
  over-long prompt does not fail, it truncates. A prompt that ever does overrun is now
  logged. The About menu's bias row reads in tokens.

  Any dictionary rule you added on the grounds that bias "was tried and lost" was judged
  while bias was not being applied; it may no longer be needed.

- **Full stops no longer appear in the middle of sentences that do not end.** Whisper
  decodes each streaming window as though it were a complete utterance, so the word at the
  window's edge arrives with a sentence ending nobody spoke.

  Usually the next decode revises it — "milk." becomes "Milk" mid-sentence — and the commit
  path's exact comparison rejects it. It failed when the edge did not move enough to change
  the text: two decodes both stopped at the same word, "milk." matched "milk.", and the word
  was committed with the stop attached. Committed words are never revised, so the sentence
  carried on around it. The giveaway was the missing capital afterwards.

  That word is now held back for one decode, by which time the window has moved and its
  punctuation is the model's considered opinion rather than an accident of where the audio
  stopped. Nothing is stripped and nothing is dropped: a genuine sentence ending commits one
  round later with its full stop intact, and a session ending on that word still emits it.

  Only words carrying `.`, `!`, `?` or `…` are affected — holding back every window-final
  word would delay every commit to fix a fault that is not there. A comma does not qualify.

- **`--all-targets` can be dictated.** A repeat of a spoken-punctuation word is no longer
  collapsed, so "cargo clippy hyphen hyphen all hyphen targets" produces `--all-targets`
  rather than `-all-targets`.

  `collapse_repeated_words` runs before both the punctuation stage and the personal
  dictionary, so anything it ate was gone before the stage that needed it. Three separate
  reports turned out to share that one cause: the double hyphen, laughter dictated as
  "ha ha ha" arriving as "ha", and a spoken "hehe" arriving as "he". The exemption list is
  **derived from the punctuation table**, so a phrase added there is covered for free.

  Ordinary repeats still collapse — "the the dog" and "very very good" are what the stage
  is for. "he" is deliberately **not** exempt: it is a pronoun, and exempting it would
  preserve every genuine stutter.

  One limit: an utterance *opening* with "hyphen hyphen" still renders one mark, since the
  punctuation pattern reads the first word as an ordinary prefix. A flag never starts a
  sentence in practice.

- **A spoken "dot" no longer capitalises the next word.** "main dot rs" gave `main.Rs`,
  "JSON dot parse" gave `JSON.Parse`, and "rocky at sign gmail dot com" gave `gmail.Com` —
  every dictated filename, method call and domain acquired a capital in the middle. By the
  time casing runs, the full stop from a spoken "dot" is the same character as one ending a
  sentence, so the separator is what tells them apart, exactly as in writing: a terminator
  now starts a sentence only when whitespace follows it. A newline still works, being both
  terminator and separator.

- **"dash" now means `-`, not `—`.** It produced an em dash, which is almost never what
  someone dictating a flag or a hyphenated word wants; the two words are used
  interchangeably in speech. This gives up dictating `—`, which had no other spelling.


- **`tools/dev-restart.sh` now rebuilds the overlay helper.** It built only the daemon, so an
  overlay-only change never reached the running HUD — it kept whatever helper binary happened
  to be on disk, which looks exactly like a change that did not work. The overlay is not a
  test target the script was right to skip; it is a second process the daemon spawns at
  runtime.

- **`govox --version` told the truth about the wrong build.** It reported `0.1.0+46.6af8baa`
  while the tree stood at `0.2.0+67.c000865` — wrong about the release and the commit, and a
  day stale. The build script was right; cargo had not re-run it. Building the same workspace
  from two checkouts into one shared target directory left several build-script units, and the
  one still feeding the binary had last run the day before.

  The git refs the build script watches are now recorded as absolute paths, and
  `tools/dev-restart.sh` checks the binary it just built against the current commit before
  restarting — rebuilding if they disagree, and refusing to restart onto a binary that cannot
  say what it is. A version string that is only sometimes correct is worse than none, and worst
  of all during a restart, which is when it is asked and believed.


- **`replace X with Y` now types Y as you said it.** Both slots were lower-cased on their
  way through the command grammar, so "replace rentsync with RentSync" typed `rentsync` —
  leaving the command unable to do the thing it is most often reached for, which is fixing
  a name the recogniser got wrong.

  The two slots are different in kind and are now treated that way. The phrase being
  searched for stays folded, since it is a search key and the search was always
  case-insensitive; the replacement keeps its capitals, because it is text going into your
  document. Punctuation is still stripped from both, deliberately — the correction pipeline
  may already have put a full stop on the end of the utterance, and preserving it would type
  a sentence ending nobody spoke.

  The corpus had agreed with this bug for 239,050 records: every recorded input to that
  stage was already lower-case, so no replay could tell the defect from correct behaviour.
  The generator now varies case across every tier 2 verb, on both sides of the command-mode
  gate. **21 records added, none rewritten.**

### Added

- **Mode phrases now take effect mid-sentence.** Saying "spelling mode", "command mode" or
  "go to sleep" used to do nothing until you stopped speaking — with streaming on, an
  "utterance" is the whole session, so the phrase was never the end of anything until the
  session ended. Everything said in between was read under the mode you had just asked to
  leave, and "go to sleep" is a request to stop *now*.

  govox now acts on a mode phrase as soon as the words are committed: the sentence in front
  of it is typed, the mode changes, and what you say next is read under the new one. This is
  how macOS Voice Control behaves.

  Only the three sustained states switch early. Ordinary commands still act at the end of the
  session, where they always have — a mode decides how everything after it is read, which is
  what makes the timing part of the behaviour rather than a detail. And if the recogniser
  hands over the phrase with later words already attached, govox falls back to the old
  end-of-session path, so this can only improve on the previous behaviour.

- **Your own spoken commands, in `config.toml`.** The last piece of macOS Voice Control's
  command model. Each entry gives a phrase and one action:

  ```toml
  [[commands]]
  when_i_say = "sign off"
  insert = "Best regards,\nRocky"

  [[commands]]
  when_i_say = "run the tests"
  press = "control+shift+t"
  while_using = "*code*"
  ```

  The field names are macOS's — "When I say", "While using", "Perform" — so the pane you
  already know maps onto the file. `while_using` uses the same wildcard rules as
  `[[feedback.app_rules]]`, and a window govox cannot name matches only unscoped commands.
  Edits take effect on save; no restart.

  Four things it deliberately will not do. It will not let you **shadow a built-in** — "delete
  that" belongs to the person who wrote it, and a phrase that collides is reported at startup
  and in `govox commands` rather than accepted and then silently never fired. It will not
  accept **both** `insert` and `press`, or **neither**; either is reported and the command
  does nothing, because which of the two was meant cannot be guessed and putting a keystroke
  in your document on a coin flip is worse than doing nothing. It will not accept a **chord it
  cannot press** — `ydotool` reports success for keys it does not have, so an unparseable
  chord caught at load is the difference between a typo and a command that silently does
  nothing for ever. And it will not make you learn a **third vocabulary**: `control+s`,
  `ctrl+s` and `command+s` all work, because the first and third are what you would say and
  the second is what the keycode table calls it.

  `govox commands` lists what you configured, what govox thinks each one does, and anything it
  rejected — so "did it take my command" is answerable without reading the log.

- **The caret pill shows which mode you are in.** The mode indicator was on the tray only,
  which puts the answer to "why did nothing happen when I spoke" on a panel you may have
  auto-hidden and are in any case not looking at — you are looking at the caret. The pill that
  follows it now takes the mode's colour and the card shows its name: command blue, spelling
  amber, asleep grey, dictation the red record dot as before. Asleep the bars are held flat,
  since audio is still arriving and a live waveform would animate energetically while claiming
  to be asleep.

  The overlay wire protocol gains one line, `mode [name]`, making it a superset of the Python
  helper's rather than byte-identical. Both helpers ignore lines they do not recognise, so the
  cross-implementation debugging seam is intact: the Python overlay drives exactly as before
  and simply never paints an indicator.


- **A stop key: `[activation] stop_key`, Escape by default.** Ends a session without
  starting one — the escape hatch for dictation running when you did not want it, and what
  macOS uses. It behaves differently in two places, and the difference cannot be hidden:

  - In a field routed through IBus preedit (`[ime] enabled = true`), a **single** Escape
    ends the session and the application never sees the key. An input method is the only
    position from which govox can *consume* a keystroke.
  - Everywhere else govox watches evdev without grabbing it, so an Escape it acted on would
    still reach the app. There it takes a **double tap** inside the `double_tap_ms` window,
    and a stray single Escape is left alone.

  So the double tap always works and the single one is a nicety where the desktop routes
  keys through us. It works in all three activation modes, does nothing when idle, and a key
  pressed between the taps breaks them — "Esc x Esc" in vim is not a request to stop.

  **The stop key discards.** Whatever the session has not already committed is thrown away
  rather than typed: the streaming hypothesis, the buffered audio, the preedit. That is the
  difference between it and every other way of stopping — the tray, the overlay's button and
  the activation key all mean "I am done, take what I said", while this one is reached for
  when dictation should not be happening at all. A stop that commits first is not an escape
  hatch; it is the outcome you were trying to avoid, and pressing it again cannot undo it.
  Utterances dispatched earlier in the same session have already been typed and are not
  recalled.

  This makes `process_key_event` conditional where it was unconditionally inert. It still
  never logs, counts by key, or retains anything: the added comparison is against one
  constant, records nothing, and every other key returns on the line it always did.

- **Tab, the arrows, Home/End and Page Up/Down land after your words too**, on the same
  path as Enter. Every one had the identical hazard: nothing enters the document until
  govox commits, so a key reaching the application first acts on text that is not there
  yet — Home goes to the start of a line the words have not joined, Tab leaves the field
  before they arrive.

  They are re-issued as a `press <key>` edit over the same vetted keycode table, so a name
  that could not be translated fails the build rather than pressing nothing. Enter keeps its
  own path, the `newline` command, which the clipboard injector can also honour.

  **A modified press is never consumed.** `shift+left`, `ctrl+home` and the rest pass
  through untouched, because re-issuing them would mean rebuilding the chord and losing a
  modifier is worse than the reordering this fixes — `shift+left` re-issued as `left` drops
  a selection instead of extending it. The rare reorder on a modified key is the lesser
  fault.

- **Enter lands after your words, not in front of them.** With preedit on, nothing enters
  the document until govox commits — so pressing Enter mid-sentence put the newline *before*
  the text, because the keystroke reached the application while the words were still
  provisional. The engine now consumes Enter, commits what is pending, and re-issues the
  newline behind it.

  The newline goes back through the correction pipeline as a bare `"\n"`, which already maps
  onto the `newline` command — the same path "new line" takes. So the injector presses Enter
  rather than typing a character, and it queues behind the commit instead of racing it.

  Enter is consumed **only** when there is a pending preedit to commit ahead of it, and only
  while a session is running; otherwise it passes through untouched. As with the stop key, it
  is consumed only if the flush can actually be delivered — losing an Enter is the failure
  this exists to prevent, merely in the other direction.

- **The engine reads the field's input hints**, not just its purpose. `SetContentType`
  carries a hint bitfield alongside the purpose, and govox was recording it only to log one
  line per distinct combination. It now decodes `MULTILINE` (bit 14, read off the installed
  IBus rather than assumed).

  That distinguishes a text area from a search box, which matters for Enter: in a
  **single-line** field Enter submits, so the field being dictated into no longer exists and
  the session ends. In a multi-line field dictation continues. A client that never reports a
  content type counts as multi-line — continuing a session is recoverable, ending one is not.

- **Spelling mode**, the third mode, from macOS Voice Control. Say **"spelling mode"** and
  then say letters: `romeo oscar charlie kilo yankee` types `rocky`. Leave with "stop
  spelling", "exit spelling", or any ordinary dictation phrase.

  It exists for the strings recognition will never get right — an identifier, a licence
  plate, a surname the model has not seen. The personal dictionary only helps for terms you
  can predict in advance; this is for the ones you cannot.

  **The alphabet is phonetic first.** Bare letters are the worst case for a speech model —
  b, d, e, g, p, t, v are barely distinguishable to a *human* on a phone line — so NATO is
  what the listing shows and what actually works. Bare letters and their written-out sounds
  ("bee", "jay", "aitch") are accepted too, as the unreliable path. Digits, `capital <letter>`
  for one uppercase, and the separators an identifier needs (space, dot, dash, underscore,
  slash, at, colon).

  Spelled output skips the correction pipeline entirely. Every stage in it exists to turn
  speech into prose — casing, spacing, punctuation, the dictionary — and this is the mode
  for strings that are not prose.

  **What it cannot spell is reported, never guessed.** A wrong character in an identifier is
  worse than a missing one, because it looks right. An utterance with nothing spellable in
  it is discarded as a misrecognition rather than typed.

  The three modes are one selection, as on macOS: entering spelling leaves command mode and
  vice versa.

- **Sleep and wake**: say **"go to sleep"** to suspend listening and **"wake up"** to
  resume, taken from macOS Voice Control. Distinct from stopping — the session, its preedit
  and its context survive, so waking carries on rather than starting again.

  While asleep, **nothing else is honoured**: text, commands, edits and mode switches are
  all discarded unread, and provisional text stops being drawn under the caret. That is what
  asleep has to mean to be trusted as a way of shutting govox up. Waking restores whatever
  mode you left — falling asleep in command mode wakes in command mode, not silently in
  dictation.

  It is not gated on `[editing] command_mode`, because while asleep waking is the only thing
  that works and must not depend on a setting. The tray shows a standing "Asleep".

  Only the two phrases macOS uses, and deliberately no shorter ones: "sleep" and "wake"
  alone are ordinary words, and a phrase that silently suspends dictation is the worst
  false positive there is. "go to sleep" is still a sentence someone could dictate, and
  since commands match as a trailing suffix it can fire mid-utterance — the accepted cost
  of the phrase macOS chose, bounded by waking being one phrase away and the indicator
  saying what happened.

### Fixed

- **Commands work again when said after other words.** "So I said hello, *delete that*" now
  fires the command and types the words in front of it.

  This was a regression, and streaming becoming the default in 0.2.0 caused it. Every
  command matches as a **whole utterance**, and under streaming an "utterance" is the whole
  session — `finish_streaming` hands over `session_text + tail` as one string. So anything
  said after a first phrase matched nothing and was dictated as text. Inline transforms —
  spoken punctuation, emoji, case, numbers — apply within whatever text arrives and were
  unaffected, which is why the breakage looked selective: 👍 worked while `command mode`
  did not.

  `start over` was the one command that kept working, because it alone is matched as a
  *suffix* — it exists to be said mid-flow. That is now how all of them are matched, over a
  trailing run of up to eight words.

  **Tier 2 is deliberately excluded from the scan.** Its patterns take a free-form slot, so
  `delete <phrase>` would match at the longest cut and swallow the sentence in front of it
  as the thing to delete. Tier 1 is bounded by its tables and cannot.

  The cost, accepted knowingly: prose that genuinely ends in command words now fires the
  command.

### Changed

- **`[correction] case_control` is now on by default.** Spoken case — "all caps hello",
  `caps`, `no caps`, and the on/off span — used to be opt-in because "caps" is an ordinary
  English word and a marker firing inside prose does not merely fail, it eats the word after
  it. The risk has not changed; the judgement has. Dictating a name, an acronym or a
  constant with no way to say "capital" is a daily annoyance, while saying "caps" alone
  mid-sentence is rare. Set `false` for the old behaviour.

  Note this default is **not** pinned by `corpus/config-defaults.json`: `case_control` is on
  that snapshot's `RUST_ONLY_KEYS` allowlist and is stripped before writing, so the golden
  config could not have caught the change. A unit test guards it instead.

### Added

- **`space bar`**, `no space` and **`numeral <n>`**, closing the last of the gaps against
  macOS's own dictation vocabulary.

  `space bar` types a space, as a *command* rather than as the text `" "`, so it reaches a
  terminal the way `new line` does. `no space` joins the words on either side — "camel no
  space case" → `camelcase`. `numeral seven` gives `7`, overriding the rule that a bare
  small number stays a word, so "I have one idea" is still prose while "numeral one" is `1`.

  `no space` cost no new machinery: it is a punctuation mark whose mark is the empty string,
  and `Attach::Tight` already means "close up on both sides". It inherits the determiner
  suppression too, so "the no space rule" is left as prose.

- **Modifier chords**: `press control s`, `press control shift z`, `press command s`,
  `press alt tab`, `press option f`, `press control f5`. Modifiers are `control`/`ctrl`,
  `shift`, `alt`/`option`, and `command`/`super`/`meta`/`windows`, and they compose in the
  order spoken. A repeated modifier is treated as a mishearing rather than a double press.

  **A letter, digit or function key needs a modifier** to count as a key. Bare `press a`
  stays text: a lone letter is the easiest thing in the language to mishear, and nobody
  dictates a single letter keypress — they say the letter. `press enter` and the other
  special keys are unchanged.

  This needed 42 more keycodes (a–z, 0–9, f1–f12), **generated from this machine's
  `/usr/include/linux/input-event-codes.h`** rather than typed from memory. A wrong code
  does not fail, it presses the wrong key; an absent one makes `ydotool key` exit 0 having
  done nothing. The original 25 rows are unchanged, which the header confirms row for row.

- **`press <key>`**, for the keys dictation could not otherwise reach: `press enter`,
  `press tab`, `press escape`, `press page down`, `press up arrow`, and the rest. `press
  the enter` and `press enter key` work too. Modelled on macOS Voice Control's `Press
  <key>`, which is the feature govox most obviously lacked.

  The key names are a **vetted table**, and that is the design rather than a detail.
  `ydotool key` accepts a name it cannot parse, exits 0 and presses nothing, so a grammar
  that passed spoken words through would fail silently. Every row resolves to a chord
  `keycodes::parse_chord` is known to accept, and a test asserts that for the whole table —
  an unreachable key fails the build instead of failing at your caret.

  This makes a bare verb safe in tier 1, so it needs no command mode: `press the button`
  names no key from the table and is dictated as text. It is also the one editing command
  that reads no field and needs no text model, so unlike `delete previous sentence` it works
  in a terminal and an Electron app.

  Keys `KEYCODES` cannot reach — function keys, space, letters beyond the few the editing
  chords use, and any modifier combination — are deliberately absent rather than guessed at.

- **`let's type` and `let's command`**, with their un-apostrophed and singular spellings:
  `lets type` / `let type`, `lets command` / `let command`. All six are listed because
  normalisation replaces an apostrophe with a *space* rather than deleting it — "let's type"
  reaches the table as `let s type` — and whether the recogniser punctuates a contraction is
  not ours to decide. A phrase that only works when whisper felt like adding an apostrophe
  is worse than no phrase.

- **Shorter ways to leave command mode**: `dictate`, `text mode` and `type mode`, alongside
  the existing `dictation mode`, `stop command mode`, `exit command mode` and `stop
  commands`. Leaving is the phrase worth shortening, because it is what you say to get back
  to writing.

  A mode phrase is matched in **either** mode, so adding one costs the ability to dictate
  that phrase as text ever again. That is why the aliases are what they are: "done" and
  "stop" are ordinary things to say on their own and were rejected for it. Whole-utterance
  still applies — "I will dictate" is text.

- **`kill` as a shorter way to say `delete`** in the motion grammar: `kill last character`,
  `kill last word`, `kill last sentence`, and `kill last three words`. `last` was already a
  direction word, so these parse on the existing `<verb> <direction> [count] <unit>` rule —
  the change is one table entry, not a new pattern.

  The reason is how long the phrase takes to say. Deleting the previous word is the most
  frequent edit there is, and "delete previous word" is six syllables against "kill last
  word"'s three. `delete` is unchanged and both spellings work everywhere.

  These are **tier 1**, so they work in ordinary dictation without command mode. That is
  what makes a bare verb worth being careful about: `kill` matches only with a direction
  *and* a unit, so "kill the process" is dictated as text, and it is deliberately absent
  from the free-form `delete <phrase>` patterns, which stay gated behind command mode.

  All 239,050 golden records replayed unchanged — no existing input reaches the new verb.

## [0.2.0] — 2026-08-19

The release that put numbers on itself. 0.1.0 shipped a working pipeline and said, in as
many words, that its accuracy was not measured. This one measures it — and the measurement
immediately found that every accuracy figure the project had published described a code
path the daemon does not take. Closing that gap is most of what is below.

The rest is the edit-and-try loop: saving a config or dictionary file now applies it, the
tray reports what is actually in effect rather than what was configured, and `govox
commands` lists every phrase govox understands.

### Added

- **An About submenu in the tray** — version, licence, model, backend and GPU index,
  injector, preedit, field reading. Each row reports what is *in effect*, not what is
  configured, so an IBus engine that never registered is visible in the menu.
- **Spoken symbol names**: "rocky at sign gmail dot com" → `rocky@gmail.com`, "usr forward
  slash local" → `usr/local`. 21 phrases. Words that are also ordinary English are not
  accepted bare.
- **Spoken case control**, off by default under `[correction] case_control`: "all caps
  hello" → `HELLO`, plus `caps`, `no caps`, and an on/off span that ends with its
  utterance, so no mode can stick.
- **`govox commands`**, listing every phrase govox understands and the setting that enables
  one that is off. Generated from the grammar tables, so it cannot drift.
- **An accuracy eval, and its first figures.** `cargo test -p govox-asr --test eval --
  --ignored` scores the configured model for word error rate, per-term recall, and the
  raw-versus-corrected gap. The clips come from transcriptions that actually failed.
  Recordings stay out of git; scores are tracked in `corpus/eval/baseline.json`.

  On the reference machine with `large-v3-turbo`: **raw WER 0.124, corrected 0.094**,
  term recall 20/27, mean decode 0.80 s. This supersedes 0.1.0's "word error rate is not
  measured" limitation.

  It also showed that **every personal-dictionary `replace` rule was dead** — not one
  fired on any clip. They were predictions of how a *different* model would mangle these
  words; the words now come out correctly on their own because they are biased. An
  ablation (`bias_prompt_token_budget = 0`) puts a number on which lever matters: term
  recall falls from 20/27 to 10/27 without bias.

  Acting on that took corrected WER from 0.094 to **0.075** and recall from 20/27 to
  **22/27** — mostly by biasing "ultra filtered milk", the phrase that prompted the eval
  in the first place, which had never been biased at all. Both its clips went from wrong
  to exact. See [docs/guides/accuracy-eval.md](docs/guides/accuracy-eval.md).
- **`tools/cut-take.py`**, for recording the eval corpus where `record-eval.sh` cannot
  run. That script prompts per clip, so it needs a TTY and exits immediately without one.
  This splits one continuous recording into clips instead, refusing to write unless every
  segment matches its expected sentence.
- **Activation keys accept a list**: `toggle_key = ["KEY_LEFTCTRL", "KEY_RIGHTCTRL"]`.
  Listed keys share one double-tap timer, so left-then-right counts as a double tap.
- **`--version` reports the build**, not the manifest: `0.1.0+14.a18ad6e` past a tag,
  `0.1.0` on one.
- **The eval can score the streaming decode path**, which is the one dictation runs and
  which nothing had ever measured. `GOVOX_EVAL_STREAMING=1` feeds each clip through
  `OnlineProcessor` in frames and reproduces the daemon's duty-cycle throttle, reporting
  decode count alongside decode time.

  It is about **twice as bad as the published figures**. Same 29 clips, `model = "small"`:
  the utterance path scores raw WER 0.124 and 24/27 term recall, the streaming path
  **0.247 and 19/27** — and it drops whole words rather than mangling them. Every accuracy
  number in this project until now described a code path the daemon does not take. This is
  a measurement, not a fix; the LocalAgreement gap it exposes is still open.

  `GOVOX_EVAL_CADENCE_S` pins the decode schedule so accuracy repeats between runs. Left
  unpinned, GPU jitter changes how many decodes a clip gets and three identical runs scored
  0.253, 0.247 and 0.248.

  Most of that gap is closed under Fixed, below; the measurement is what found it.
- **`stream_trace`**, which replays one clip through the streaming path and prints every
  window, every word the model returned with its timestamps, and what the agreement buffer
  did with it. An aggregate score says a word is missing; this says where it went.
- **Saving `config.toml` or `dictionary.toml` reloads them.** Both files are watched, and a
  save applies within about a third of a second — no tray click, no restart. Adding a word
  to the personal dictionary is an edit-and-try loop, and a step between "save" and "try"
  that lives in a menu is a step that gets forgotten: the next utterance came out unchanged
  and the dictionary looked broken rather than merely unloaded.

  The watch is on the parent *directory*, so an editor's atomic save — write a temporary
  file, rename it into place — is noticed every time rather than only once, and a
  dictionary written for the first time is noticed at all. A save that changed nothing says
  nothing; the tray's Reload item still answers whatever the outcome. Which sections a
  running daemon can adopt is unchanged: `[correction]`, `[logging]`, `[feedback]
  app_rules` and the dictionary, with anything else reported as needing a restart.

### Fixed

- **`--config` reached the reload.** The path was used at startup and then dropped, so
  clicking Reload — and, now, saving the file — re-read the *default* configuration
  location instead of the file the daemon was started from, and reported success doing it.
- **Reloading the personal dictionary now re-biases recognition.** It was loaded in two
  places and only one of them reloaded: replacements took effect at once, while whisper's
  initial prompt kept the word list it was given at startup. So a reload said "Reloaded
  dictionary." and the word you had just added still came out wrong — and bias is the half
  that matters, with the eval scoring term recall 20/27 with it and 10/27 without.

- **Streaming dictation no longer drops words out of the middle of a sentence.** "I need to
  stop at the store" was landing as "I need to at the store" — not a mangled word, a
  missing one, on audio the model transcribes perfectly in a single pass.

  whisper.cpp's word timestamps move between decodes of overlapping windows: the same
  "the" was reported at 1.28–1.57 s in one decode and 0.80–0.99 s in the next. The commit
  filter discarded anything starting more than 0.1 s behind the commit point as
  already-typed, so a word that had never been committed was thrown away — permanently,
  since its audio stays in the window but the word is never offered again. A second defect
  compounded it: the repeat guard only looked five words back, and stopped working once a
  sixth word was committed while the window still held it.

  The already-committed prefix is now identified by matching text against the committed
  tail — longest match first, no length cap, case and edge punctuation ignored — with
  timestamps demoted to a sanity check at the join. On the corpus at a pinned cadence:
  **raw WER 0.227 → 0.160, corrected 0.200 → 0.124, term recall 19/27 → 22/27**, and no
  word is duplicated on any of the 29 clips.

- **Long dictation sessions no longer type words twice or lose the words after a trim.**
  Two defects that only exist once the audio buffer passes `buffer_trimming_sec`, so no
  single corpus clip could reach them — every clip is under 8 s against a 10 s limit.

  A session dictated as "but the pipeline runs in GitLab" came out as "but **the the**
  pipeline **runs runs** in GitLab". The already-committed prefix was matched by requiring
  the whole committed region to line up from its first word, and the model revising any one
  word behind the commit point broke it — "Demir" became "Demerr" six words back. Only the
  last few committed words are matched now, and where they land in the hypothesis is
  searched for rather than assumed.

  Separately, trimming cut flush at the last committed word, leaving the *uncommitted*
  words after it to be re-decoded with no run-up: "runs in GitLab" was correct before a
  trim and came back from the 1.1 s fragment afterwards as "In GitHub", then never
  recovered. The cut now stays 2 s behind the commit point, yielding to a backstop that
  keeps the buffer inside its limit.

  Long-session word error against a one-pass decode of the same audio: **0.081 → 0.032**,
  at no measurable decode cost. The corpus improved too — **raw WER 0.160 → 0.146,
  corrected 0.124 → 0.115** — because the tail match is more robust on short clips as well.

  `stream_trace` now takes a comma-separated list of clips and joins them into one session,
  which is what made both of these visible.

- **Five recurring mis-hearings now corrected**: `Glovertown` arriving as "Govertown",
  `Lewisporte` as "Lewisworth", `Jira board` as "Gerobord", `BuildingStack` as
  "BuildingSack", `Rentsync` as "Durensync". These are personal-dictionary `replace` rules,
  so they live in `~/.config/govox/dictionary.toml` rather than in this repository.

  The dictionary's standard for a rule is "the same thing wrong the same way more than
  once", and until now that was untestable — the streaming decode did not repeat between
  runs, so every observation was a sample of one. Pinning the decode schedule
  (`GOVOX_EVAL_CADENCE_S`) fixed that: each string above was produced *identically* at three
  different cadences, and all but one on the whole-utterance path as well.

  Streaming corrected WER 0.115 → **0.094**, term recall 22/27 → **27/27**; utterance
  0.091 → **0.082**, 24/27 → 26/27. Raw WER unchanged on both paths, which is the point —
  a rule runs after recognition and cannot flatter the recogniser.

  A sixth rule fixes `cached` → "cash" as a **phrase** (`cash version`), because `cash` is
  an ordinary word and a bare rule would rewrite "I paid cash for it"; whole-word matching
  applies to the entire source, so only the phrase matches. Streaming corrected WER falls
  further to **0.089**.

  `Appleton` → "Hamilton", the other long-standing failure, turned out to need no rule at
  all: it was `large-v3-turbo` behaviour and does not occur under `small`, the configured
  model since 2026-08-16. A rule for it would have risked a real place name to fix nothing.

  Adding these terms to the *bias* prompt instead was measured and rejected — it fixed
  individual clips and cost more elsewhere, taking raw WER 0.146 → 0.160 (`Jira board`) and
  0.146 → 0.156 (`cache`).

- **Swapping keyboards no longer silently stops dictation.** Keyboards were enumerated once
  at startup. Unplugging one ended its reader with a "keyboard disconnected" warning and
  nothing else; plugging one in was never noticed at all. The daemon carried on looking
  perfectly healthy — running, model loaded, tray normal — while being unable to see the
  activation key, and the only way back was a restart.

  A supervisor now rescans when a reader dies and when the contents of `/dev/input` change,
  so a keyboard plugged in mid-session is picked up within about a second. Verified against
  a real device created through `/dev/uinput`: appearance detected in 0.1 s, removal logged
  with the device path, and the other keyboards unaffected.

  Startup still fails hard when no keyboard can emit the activation key — that is usually a
  missing `input` group and worth stopping for — but a keyboard going away later is now a
  warning, because it can come back.

- **Two utterances into a terminal no longer run together** — `…it does now.this is fun!`.
  One flag governed both prose rules and utterance joining. A terminal needs prose rules
  off but the space kept; a URL bar needs neither, so `example` + `dot com` still makes
  `example.com`.
- **`Ctrl+C` twice in a terminal no longer starts dictation.** Double-tap counted any two
  presses inside the window, so a repeated shortcut read as the gesture. An ordinary key
  now cancels a pending tap; modifiers do not.
- **An emoji no longer fails the utterance where `wl-copy` is absent.** The router used the
  clipboard without checking there was one. A ydotool-only session now types what it can,
  drops what it cannot, and says so. With neither backend the About row reads
  `nothing available`.
- **The About submenu says what is true.** The licence comes from the manifest; the
  injection row names the backend that carried the text, not the one chosen; the GPU index
  is labelled `requested`, because whisper.cpp reports nothing back.
- **The HUD no longer sits under the desktop panel.** The GNOME top bar covered its top
  21 px, because X11 reports a monitor as its full rectangle. Placement now respects
  `_NET_WORKAREA`.
- **Spoken emoji reach the document.** No keycode produces an emoji, so `ydotool type 👍`
  exited 0 and typed nothing. Emoji now go by the clipboard.
- Removed a pointer to `docs/reference/commands.md`, a file that never existed, from
  `config/default.toml`.
- **The README no longer promises that a mistyped config key is caught.** An unknown
  *section* is rejected, but an unknown *key inside* one is accepted and ignored, so
  `beem_size` silently did nothing while the docs said it would be reported.

### Changed

- **The recogniser reuses one `WhisperState` instead of allocating per decode**, cutting a
  streaming decode from 0.240 s to 0.215 s. Because captions cannot arrive faster than a
  decode completes, that is visible as words keeping up rather than as a GPU statistic.

  It is not behaviour-neutral. Given identical windows, 6 of 29 clips now decode to
  different text — a small net gain here (raw WER 0.242 → 0.227, corrected 0.229 → 0.200,
  term recall 20/27 → 19/27), reproducible run to run, but decode output now depends on
  decode history. The worker also leaks the model at shutdown rather than freeing it:
  freeing raced process exit and segfaulted inside the Vulkan driver.

  Three other candidates were measured and **rejected**: `temperature_inc = 0.0` (~5%
  faster, costs 0.035 WER and four terms), raising `n_threads` (no effect on a GPU build),
  and scaling `audio_ctx` to the window — which gave no speedup at all and aborts the
  process through whisper.cpp's DTW assert. See `docs/guides/accuracy-eval.md`.

- **Double-tapping either Control is the default shortcut**, replacing `toggle` on
  `KEY_SCROLLLOCK`. The mode and the key are one decision: Control is pressed constantly,
  so `toggle` on it would start dictation on every copy. Existing configs are unaffected.
- **Input devices are identified by backend id rather than label.** `govox devices` prints
  the id — `hw:CARD=Microphones,DEV=0` — and `[audio] device` prefers it, because labels
  are neither unique nor stable. An unambiguous label still works. The listing is longer
  now: the backend enumerates every ALSA PCM variant, and the id tells them apart.
- **Streaming is on by default.** Words now appear as provisional text while you speak,
  rather than only when the utterance ends. Set `[streaming] enabled = false` for the old
  behaviour.
- **`[recognition] compute_type` is gone.** It was a CTranslate2 setting that whisper.cpp
  cannot honour — quantization is baked into the GGUF file — so it never took effect. A
  config that still sets it keeps loading and now says so at startup. Point
  `[recognition] model_dir` at a quantized model instead.
- The `model` and `download_policy` defaults stay conservative — `small` and `offline` —
  and `config/default.toml` now explains why rather than leaving it to look like drift.

### Internal

- **`tools/model-sweep.sh`** scores every candidate model against the eval corpus.
  The switch to `large-v3-turbo` was made on one bad transcription at ~5.5× the decode
  cost, and had never been checked. It holds up on word error rate — turbo is the most
  accurate at 0.067 — but **`small` has better term recall (24/27 against 22/27) at half
  the decode time**, getting `Appleton`, `Gander` and `Rentsync` right where turbo does
  not. Turbo substitutes "Hamilton" for `Appleton`: a stronger language model overriding
  rare proper nouns with common ones.

  The sweep also overturned two claims in the model guide: bigger is not monotonically
  better (`base.en` is worse than `tiny.en`, `medium.en` worse than `small`), and the
  `.en` builds are not reliably better than their multilingual twins — plain `small` beats
  `small.en` on accuracy at identical decode cost. Both claims were inherited rather than
  measured.
- **The recognition bias prompt is a sentence, not a word list.** Whisper reads
  `initial_prompt` as the transcript preceding the audio, and `Newfoundland Labrador Gander
  Gambo …` is unlike anything it was trained on. The same terms wrapped in a sentence take
  raw WER from 0.128 to **0.097** and corrected WER from 0.075 to **0.067** on the eval
  corpus — two clips better, none worse, no term added or removed. Comma-separating them
  undoes the gain, so the list stays space-joined.
- Migrated to cpal 0.18, which split `Device::name()` into `Display` and `DeviceId`.
- **Tests run under `cargo nextest`**, as CI does. The golden corpus is 144 s of a 146 s
  run, so `GOVOX_GOLDEN_SAMPLE=50` gives a ~6 s inner loop.
- **The streaming processor decodes through a trait**, `WordRecognizer`, replacing a dead
  `Recognizer` that nothing implemented. Its window trimming and timestamp arithmetic are
  now tested against a scripted recognizer instead of needing a loaded model — a wrong
  offset there does not crash, it silently drops words from the session. A second
  recognition engine becomes an added implementation rather than a rewrite.
- **A failed decode reports as `RecognitionFailed`**, not `InjectionRejected`. Model faults
  used to be logged as injection faults, sending a reader to the wrong subsystem.

### Known limitations

- **Streaming still trails a whole-utterance decode**, though no longer by much: corrected
  WER 0.089 against 0.082 on the same 29 clips under `small`. It was 0.247 against 0.124
  when first measured. The remaining gap is a LocalAgreement question and is open.
- **Tested on one desktop only** — GNOME on Wayland, Ubuntu 26.04, one pair of GPUs.
  Other desktops, X11 sessions and distributions are unexplored rather than known-broken.
  `docs/reference/environments.md` records exactly what has and has not been run.
- **Whisper hallucinates on silence**, answering with stock phrases such as
  `www.github.com`. There are guards at both ends of a session plus a content check, but a
  new variant may still slip through.
- **`ydotool` is required** for the non-IBus path, which means its daemon running with
  access to `/dev/uinput`.
- **The GPU backend is a compile-time choice.** Vulkan is the default; CUDA and CPU-only
  are separate builds, and neither has been exercised. `device = "cuda"` on a CPU build is
  a startup error naming the fix, never a silent fallback.
- **Streaming preview cadence is bounded by decode time**, so a large model makes the live
  text arrive in larger, less frequent jumps.
- **The accuracy corpus is personal.** Its 29 clips are transcriptions that failed on this
  machine, in one voice and one accent, and the recordings stay out of git. The scores are
  a regression signal for changes to this pipeline, not a claim about whisper in general.

## [0.1.0] — 2026-08-14

First release. govox dictates into any application on a Wayland desktop: press a key,
speak, and the words appear in whatever has focus. Everything runs locally — audio never
leaves the machine, and the daemon works with no network once the model is cached.

### Added

- **Dictation into any application.** Text goes in through IBus as provisional (underlined)
  text where the toolkit supports it, and through synthetic keystrokes via `ydotool` where
  it does not, so it reaches GTK, Qt, terminals and Electron alike.
- **Streaming recognition.** Words are committed once two successive decodes agree
  (LocalAgreement-2), so on-screen text firms up instead of flickering.
- **Correction pipeline.** Spoken punctuation, numbers and units ("twenty five dollars" →
  "$25"), spoken emoji, filler removal, sentence casing, and a personal dictionary for
  names the model mishears.
- **Editing commands.** "delete that", "capitalize that", "undo", and a command mode in
  which nothing is typed unless it matches a command — so a misheard instruction cannot
  land in a document as text.
- **Password-field refusal.** Anything spoken into a password field is discarded without
  being typed, routed, or shown as provisional text; the check runs before the action is
  routed, so a misheard "command mode" cannot change govox's state either.
- **Desktop feedback.** A tray icon, a HUD that follows the caret with per-application
  offset rules, notifications, and chimes. Each degrades independently and none can stop
  dictation.
- **CLI.** `govox run`, plus `doctor` (reports every subsystem and what would fix it),
  `devices` and `keys`.
- **Configuration** in `~/.config/govox/config.toml`, layered over documented built-in
  defaults. Unknown keys are rejected at startup rather than ignored.
- **Model management.** GGUF Whisper models from `tiny` to `large-v3-turbo` are fetched on
  first use and cached, with offline and cache-first policies.

### Known limitations

- **Tested on one desktop only** — GNOME 50 on Wayland, Ubuntu 26.04, one pair of GPUs.
  Other desktops, X11 sessions and distributions are unexplored rather than known-broken.
  `docs/reference/environments.md` records exactly what has and has not been run.
- **Word error rate is not measured.** No corpus with reference transcripts exists yet, so
  accuracy claims are deliberately absent.
- **Whisper hallucinates on silence**, answering with stock phrases such as
  `www.github.com`. There are guards at both ends of a session plus a content check, but a
  new variant may still slip through.
- **`ydotool` is required** for the non-IBus path, which means its daemon running with
  access to `/dev/uinput`.
- **The GPU backend is a compile-time choice.** Vulkan is the default; CUDA and CPU-only
  are separate builds. `device = "cuda"` on a CPU build is a startup error naming the fix,
  never a silent fallback — but the CUDA and CPU builds have not been exercised.
- **Streaming preview cadence is bounded by decode time**, so a large model makes the live
  text arrive in larger, less frequent jumps.

### Release artifacts

`govox` and `govox-overlay` for x86_64 Linux, built on Ubuntu 24.04 with the Vulkan
backend so the glibc floor is 2.39 rather than the build host's own. Requires
`libvulkan1`, `libasound2`, `libstdc++6` at runtime, plus `ydotool` and `wl-clipboard`.
Reproduce with `tools/build-release.sh`.

Whisper models are **not** bundled; the first run downloads the configured model from
Hugging Face, so it needs network and several GB of disk once.

[Unreleased]: https://github.com/rockyburt/govox-rs/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/rockyburt/govox-rs/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/rockyburt/govox-rs/releases/tag/v0.1.0
