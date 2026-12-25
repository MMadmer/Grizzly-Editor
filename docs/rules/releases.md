# Releases, the Mod Browser, updates, feedback

## Mod releases

- **Mod → Package Release…** / `mod.package` (`gz-release`'s `package.rs`)
  writes three kinds of files into `<project>\releases\<version>`: the
  descriptor `<id>.update.ltx`, the file index `<id>-<version>.files` and the
  package `<id>-<version>.zip` (`.partN.zip` when split: every package stays
  under the 650 MB VirusTotal takes - `format.rs` `PART_INPUT_LIMIT` - unless a single file
  alone is larger, because the Mod Browser lists only packages VirusTotal knows).
  The game's module updater reads exactly these from the latest GitHub release
  of `[update] github`.
- **The update pack is a fourth file, and optional everywhere** (`<id>-<version>.pack`, `gz-release`'s
  `update_pack\`; MOD_UPDATES 2.6): what changed since the three newest older releases - the published ones of
  `[update] github`, read without an account and by byte ranges, those of `releases\` where they are the same or
  the only ones -, proved against the index before it takes its name and named by the descriptor's `update_pack`
  before the signature. It is no package: the scan, the catalog and the manual install pass it by, one that would
  save too little is not made, and a failure to make it is a warning, never a refused release.
- The file index names every file's SHA-256, size, package, data offset,
  packed length and method. The game never parses a package as a zip: it asks
  GitHub for the byte ranges the index names and downloads only the files that
  differ. So the index must state what is ON DISK — offsets, packed lengths
  and methods are READ BACK from the finished archive (`package.rs`, the editor's own
  zip reader in `zip.rs`), never worked out from what the writer was asked to do;
  the content hash is taken while the file is fed to the zip. Anything that
  rewrites a finished package (another zip tool, a changed compression
  setting applied afterwards) invalidates its index.
- The descriptor and index names and formats, the package names and the package
  layout (every entry `modules/<id>/` + its index path, UTF-8 names, no path
  twice) are a **FROZEN contract shared with the game**. The normative text is the game
  repo's `docs/dead-air/MOD_UPDATES.md`. It was frozen before the rest
  of what a module ships: a published release lives on GitHub, outside both
  repositories, and has to install forever. Change it ONLY by adding optional
  keys, sections or index records; anything else is a paired change that
  starts in that document.
- A package always holds the COMPLETE module - never a patch or a delta. It is
  staged through the real module export (`gz-build`), so a release
  ships what a build ships and refuses what a build refuses. The same zip is
  the manual install: extracted into the game folder it lands in
  `modules\<id>`.
- Manifest metadata rules (`gz-mod`'s `rules.rs`: `validate_version`, `validate_website`,
  `validate_github_repo`, the quoting of `name`/`author`/`description`) mirror
  section 1 of the same document. **One table judges a value everywhere**: the reference's rows
  (`reference.rs`: each key with what it takes) feed `accepts`; `refusal` is what `mod.set` and the form
  turn a value away with, and `validate` - positioned, a line for every problem - is what `asset.check`,
  `mod.info` and every build say of the file. What the editor refuses to save is an error there (version,
  website, tags, target, a mode id, the repository, a global's name); a key or a value of `[world]`,
  `[screens]`, `[screen.<id>]`, `[track.<id>]` that no reader takes is a warning; a key of a section the
  editor keeps as written is never reported. The tag vocabulary is `gz_mod::TAG_VOCABULARY`. The website allow-list (AP-PRO, ModDB) is
  enforced on BOTH sides: the game ignores any other link, the editor refuses
  to save it. Extending it is a game release first.
- **A module's links are `mod.ltx [links]`** (the game's MOD_UPDATES 1.5): `ap_pro`, `moddb`, `telegram`,
  `discord`, `boosty`, `patreon`, each a page of its own service and nothing else (`gz_mod::LinkKind`,
  `validate_link` - the game's `XMS::ValidLink` and the catalog's `valid_link`, rule for rule, held to one
  list of cases on the three sides). **GitHub is never written**: the card's GitHub link is `[update]
  github`. The older `[module] website` is read as the AP-PRO or the ModDB link while `[links]` names none
  of that kind (`Manifest::link`, `Manifest::page` - the module's own page, which the Mod Browser asks
  for), and `mod.set` writes it there. Mod Settings shows a row per service; a release's card carries the
  links under their keys and `website` for games that know no others. The game draws a small round
  picture per link on the module's card.
- `releases\` is editor-only (`gz-project`'s `rules.rs` `is_editor_only`): never shown
  as content, never exported, never packaged. Inside the project a release may
  only be written under `releases\`.
- **Publish Release** (toolbar, Mod menu) / `release.publish`
  (`gz-publish`, the GitHub side in `gz-github`) packages and then publishes
  to `[update] github`. The order is the point: assets go into a DRAFT, every
  stored asset is checked against the package result (name, size, SHA-256
  digest), and only then the draft is published with `make_latest` - the game
  reads the latest release alone and must never see one that is half there. A
  published tag is never overwritten (refused: raise the version, or delete
  the release first - the game compares content for a release of the installed
  version and offers a republished one as a fix, game repo MOD_UPDATES.md 3.1);
  a leftover draft of the same tag is reused; a tag this project deleted within
  the last hour is not offered again (`releases\deleted.tags`, `gz-publish`'s `tags.rs` `fresh_tag`:
  `v<version>`, `-r2`, `-r3`, ...) because GitHub keeps serving a deleted
  release's files under a reused tag for minutes - seen live - while any
  published `v<version>[-rN]` still means "this version is out"; a latest release that carries another
  module's descriptor is refused, because this release would hide it.
- **The Publish Release dialog** (L, `gz-ui-release`'s `publish.rs`) only SHOWS the module, in one Release line (name, version, repository) above the Notes; Tag, Title, Options, Requires Game, the Author Key and the account wait under More unless they are what stops the release. Mod Settings edits the first ones, Requires Game is the linked game's version (`release.publish requires_game=`
  names another), a locked key asks for its password in its row (the same
  key line as Package Release's). The dialog never writes
  `mod.ltx`. It reads the repository's releases as it opens (`ui.dialog open
  id=publish_release` starts the read, a job of the project) and
  lists a version that is already out - `v<version>` or `v<version>-rN` published -
  as a problem before the click, with Open Mod Settings and Open Releases; Publish
  stays off until the read ends, and a read that fails is only a note (GitHub
  checks again). Every problem is listed at its top. It closes when the job starts:
  the progress is the Task Center's card (Stop Publishing), from the packaging through
  the upload, and the toolbar's Publish button, whose label never changes with the job
  (the state is in its tip) and which brings the card back; the result is the kit's result dialog.
- **Publish Release scans a listed module's release first** (`gz-publish`'s `scan.rs`, the same
  VirusTotal scan Submit runs, `gz-github`'s `scan.rs`): after packaging and BEFORE anything is created
  on GitHub it reads the catalog index, and a module the index lists has its packages
  scanned on VirusTotal with the author's own key - the catalog only looks packages up
  and holds back a release VirusTotal does not know. **A listed module's release leaves
  only with a VirusTotal report of every package**: its players take it through their
  updates at once, before the catalog's next look. No key, `block`, `too_large`,
  `analysing` or `unavailable`: not published, the error says why and when to publish
  again (`refused`). Not listed: no scan, no VirusTotal request (listed under
  `[withdrawn]`: a warning that its Mod Browser players do not get the release). The
  index not answering: a key scans - a missing report is then only a warning, nobody
  can tell whether the module is listed - and no key publishes with a note. The job's
  state is `scanning` meanwhile, and `release.publish` answers `virustotal` `{state,
  packages}` (`none` = no scan needed).
- **Releases** (a tab of its own: toolbar, Mod > Releases, `ui.tab`;
  `gz-ui-release`'s `releases.rs`) / `release.list`, `release.edit`, `release.delete` (`gz-publish`'s `manage.rs`) lists what the
  repository holds, drafts included, in a sortable table (Tag, Title, State, Published in local time, Files
  "3 files · 15 KB") with the selected release's details beside it (`release.view
  select=`, `edit=true` puts `dlg.edit_release` up to look at). Delete...
  (GhostDanger in the details toolbar, the row's context menu in the error colour,
  Del) asks through the kit's confirm. It edits the title and the notes of a release
  (`gz-github`'s `github.rs` always sends `make_latest` with the mark's
  current place - GitHub's default for an edit would move Latest onto the
  edited release, and Latest is what players are served), and deletes one
  release together with its
  git tag - the release FIRST, the tag second: a published release whose tag
  vanishes first turns into a draft instead of going away. A draft owns no tag,
  so none is touched for it. GitHub keeps no copy. The question therefore names the
  release, its files and the tag, says what players get instead when it is the
  latest one, and keeps Cancel as the default; the command asks nothing and
  never opens a window of the editor. A failure is a banner sentence naming what
  failed ("The releases could not be read: ..."); `release.list`'s `error` stays raw. A permission prompt, where one is wanted,
  belongs to the caller: `release.delete` is a `destroy` command, so it comes through the bridge's
  `grizzly_destroy` (`destructiveHint`) and a client can ask
  on exactly that call, while an unattended agent still runs straight through.
- The account token comes from the environment, the Windows Credential Manager
  or `gh auth token`, in that order (`gz-github`'s `account.rs`, `cred.rs`). It is never written into the project, a
  log or an answer; the one request that carries one is
  `release.account action=save_token`, which stores it. It is sent to
  `api.github.com` / `uploads.github.com` only - the upload address comes out of
  a response body and is checked before the token goes there. `-qa_github` plus
  `GRIZZLY_GITHUB_API` / `GRIZZLY_GITHUB_WEB` point the client at
  `tools/qa/github_mock` (Go, stdlib), on this computer only - without them a QA run speaks to nowhere; in that
  mode only `GRIZZLY_GITHUB_TOKEN` and a separate QA credential are read, so a real token cannot reach a mock.
  `tools/qa/test_mod_publish.py --project <project>` drives the whole path over
  MCP against that mock on a COPY. Publishing is
  never tested against GitHub itself: a release there is public.
- The device sign-in ("Sign in with GitHub") stays hidden until `CLIENT_ID` in
  `gz-github`'s `endpoints.rs` holds the client id of the editor's GitHub OAuth app.

## The Mod Browser (gz-catalog, gz-release, gz-github)

- The game's in-game Mod Browser lists modules from a catalog repository
  (`MMadmer/darf-mods`, served by GitHub Pages / jsDelivr / raw - the same mirrors
  as the game's `kMirrors`; change both together). The contract is the game repo's
  `docs/dead-air/MOD_CATALOG.md`: normative, changed by editing the document.
- **The author key is a FILE the author keeps**, never a secret of this computer:
  `Documents\Grizzly Editor\Keys\author.xkey` unless the author picks another place,
  never inside a project; `Documents\Grizzly Editor\catalog.ltx` remembers where it
  is (`gz-release`'s `keys.rs`). Optionally password-protected (PBKDF2-SHA256 600000 + an HMAC-SHA256 stream +
  a MAC, MOD_CATALOG 4.1; `keyfile.rs`), opened once per session, wiped when the editor closes.
  Creating a key never overwrites a file. The format is byte-compatible with the
  catalog's `tools/catalog/xms_catalog.py` - QA cross-checks it both ways.
- **Package Release signs.** The descriptor gets `[card]` (`card.rs`: the manifest with its
  string ids resolved, the mode, the tags, the thumbnail and mod.ltx pinned by size
  and hash) and a last `[signature]` over every byte before it, line ends as
  written (`signed.rs`; ECDSA picks a nonce, so two signatures of one text differ and the contract is
  verification). A missing or locked key gives an unsigned release and a warning of its own, never a
  refused build. Nothing may edit a signed descriptor afterwards.
- **The content rules run at packaging** (`content.rs`): MOD_CATALOG 8
  (extensions, program/archive magic bytes, dot names) and the script report of
  10.3 over the staged files - warnings plus `catalog_content` in `mod.package`,
  the release is written anyway: a module outside the catalog ships what it likes.
  The tokenizer, the rules and the messages are the catalog's `catalog.py`, ported;
  change both or neither.
- **The editor reads all the code a module ships, at every build** (`gz_mod::code`: one scan for the
  module build, the packaging and the catalog's check). Code is what the game runs as Lua: scripts
  (`.script`, `.lua`), shader scripts (`.s`) and the strings of the assets that carry code as text
  (`.nqasset`, `.behasset`, `.pdaasset` - a string that calls something is read as a script). What the
  game's protected mode refuses (ffi, `string.buffer`, `jit.util`, `os.execute`, `io.popen`,
  `forgot_password`, ...) is a warning of the build and blocks a listing; what a reviewer looks at
  (computed loads, `debug.*`, a program of the system named in a string, ...) is counted. `mod.build`
  answers `code { refused, review }`.
- **The network is a fact, never a problem** (the game's MOD_CATALOG 10.4, `gz_mod::code::network_line` -
  the game's `xms_netrule.h` and the catalog's `network_line`, one rule held to one list of cases on the
  three sides). A module whose code names the game's network API (`xms.http`) or a library or program
  that reaches the network by itself works with the network: the game marks it "Network access" on its
  card and before an install. The editor says so where the author meets a result - a footnote of the
  build's, the packaging's and the publish's result dialog (`ResultSpec::notes`, the information tone),
  `network { used, places, count, note }` in `mod.build` and `mod.package`, a note among Submit's
  requirements - and never in a warning, an error or a log line of either. Package Release writes
  `network = 1` into the card; a published card without it over code that works with the network blocks
  the submission (the catalog refuses it the same way).
- `[module] thumbnail` / `tags`: the editor makes `thumbnail.dds` at the module root
  (the middle square, 256 x 256, DXT1 - DXT5 with transparency -, every mip level)
  from any picture; Mod Settings (Mod Browser page, `gz-ui-mod`'s `settings.rs`) keeps a chosen picture in
  `temp\` until Save, and Remove deletes only that editor-made file. Tags come from the fixed
  vocabulary (`gz-release`'s `browser.rs`), picked, never typed. `mod.thumbnail from=<picture>`; the tags are
  `mod.set`'s.
- **Mod > Submit to Mod Browser** / `release.catalog_status` (read: `status`, `check`, `submission`) and
  `release.catalog` (publish: `scan`, `submit`, `withdraw`; `gz-catalog`): one job at a time,
  started by the window or a command alike. `check` is section 7 against the latest
  release fetched anonymously the way the game fetches it (the account must own
  `[update] github`; content is read from this computer's copy only when the local
  descriptor is byte-identical and every package hash matches - otherwise a note);
  `scan` runs the VirusTotal scan (below) with the author's own key (Credential
  Manager `GrizzlyEditor:VirusTotal`, or `VT_API_KEY`); `submit` checks again, scans,
  then submits (below); `submission` follows it: its state, the catalog's verdict,
  and whether the index lists the id with this key.
  A submission is public from its first second; the window says so under Submit.
- **Submit is the L kit dialog `Submit to Mod Browser###dlg.catalog_submit`** (`gz-ui-release`'s `submit.rs`), of a
  fixed height (what the check finds scrolls inside; its height never moves while a
  job runs), cards (`gz-ui`'s `card.rs`): Author Key; Requirements (failures first,
  the met ones folded under "Met (n)", VirusTotal findings left out); "VirusTotal
  (required)" - the one place the verdict appears, its open state in the Required
  tone, never grey; [Scan] [Open Report] [Forget VirusTotal Key] (never the author
  key); Submission ("Submitting opens a public issue at github.com/<catalog> from
  <login>."; "Not submitted yet." only once GitHub answered - until then it looks
  the submission up, `submission.known`); Withdrawal. Every card button is
  Secondary. While a job runs the footer shows the kit's busy status (spinner and
  stage), a Stop button named after the job (Stop Checking, Stop Scanning, Stop
  Submitting, ...) and Hide; the submit button keeps the width of its widest label
  ("Scan and Submit", "Scan and Update", "Update Submission", "Submit").
- **The VirusTotal scan is the author's, and required** (`gz-github`'s `scan.rs` and `vt.rs`, one
  routine for Submit and Publish Release). The catalog NEVER uploads and never waits
  for an analysis: it only LOOKS packages up by SHA-256 - one VirusTotal does not know
  refuses the submission ("scan it with your own key"), one still analysing waits,
  `block` refuses, `clean` / `warn` pass - and a new release of a listed module whose
  package VirusTotal does not know is held back until it does. The scan: every package
  looked up, one VirusTotal does not know uploaded from this computer (only the bytes
  the descriptor pins), its report waited for - a file VirusTotal never saw answers 404
  until its first analysis ends, which is waited out too - about ten minutes at most,
  cancellable, with stage text. Every VirusTotal request waits its turn at the free
  API's 4 a minute (one pace shared by every job), a 429 is waited out
  a few times, a refused key or a used-up quota ends the scan. A package ends `clean` /
  `warn` / `block` (the index's policy), `analysing`, `unknown`, `too_large`,
  `unavailable` or `no_key`; the scan's state is the most decisive one.
  `check` only looks up: no key is a `block` finding that says where a free key comes
  from; a package without a report - VirusTotal does not know it, is still analysing it,
  did not answer - is `required` (orange): a requirement the submission
  meets by itself, so it sets no `blocking`, and NEVER a grey note - an author read the
  grey dot as "optional" once. The dialog keeps its "not scanned yet" line in the
  Required colour, and its button reads "Scan and Submit" until every package has a
  report. `submit` scans after the check and sends only on a report - `clean` / `warn`;
  everything else sends nothing and says why, `analysing` / `unavailable` with "submit
  again": VirusTotal answers 404 for a file until its first analysis ends, and the
  catalog refuses a 404 as a package nobody scanned. `release.catalog_status` answers `virustotal`
  `{state, packages}` - what the last check looked up or the last scan found.
- **A submission is an ISSUE of the catalog, not a pull request** (`gz-github`'s `catalog.rs`). GitHub blocks
  `pull_request_target` by default in public repositories and holds a fork's first
  pull request for a manual approval nobody gives; an issue starts the catalog's
  workflow with none of that. No fork, no branch, no pull request, and no special path
  for the catalog's owner:
  - title `Submit <module id>`; the body starts with `<!-- xms-catalog submission -->`,
    one line for people, a blank line, then a fenced block opened by a line of exactly
    ```` ```ini ```` that holds EXACTLY the text of `mods/<id>.ltx` and
    closes with ```` ``` ```` on its own line - the catalog commits that text itself -
    then the links, the VirusTotal verdicts and the editor's check;
  - one open submission per module and account: submitting again EDITS the body of the
    account's open `Submit <id>` issue (the edit makes the catalog judge it again);
    with none open - the last was accepted or refused - a new issue opens;
  - nothing is sent when the catalog's default branch already holds `mods/<id>.ltx`
    with exactly this text (a note says so);
  - the submission is found as `GET issues?creator=<login>&state=all&per_page=100`
    (newest first, every page): the newest entry titled exactly `Submit <id>` without
    a `pull_request` key.
- **The catalog judges and lists by itself** - nobody reviews by hand, and no editor
  text may say that a maintainer reviews or merges. A workflow of the catalog
  repository, running as `github-actions[bot]`, judges every submission: accepted, it
  commits the file and closes the issue; refused, it closes the issue (a GitHub account
  younger than the catalog's minimum age is refused too, with the day it may submit
  again); waiting (VirusTotal still analysing, the day's quota of new modules used up),
  it leaves the issue open and looks again every half hour. It says so in a comment: the body starts
  with the line `<!-- xms-catalog verdict=STATE -->` (`accepted` / `waiting` /
  `refused`), the next non-empty line is one plain-text sentence summing it up, then a
  blank line and a Markdown report the editor ignores. The NEWEST such comment is the
  verdict in force, and **only `github-actions[bot]` counts**: anyone can post a
  comment that looks like one. The comments are read oldest first, every page, into
  the submission's verdict (`release.catalog_status` `submission.verdict` /
  `submission.verdict_text`); a submit that sent something leaves them empty - the
  catalog has not judged the new text yet. The window shows the sentence under an open
  submission; a closed one reads as accepted or refused by its verdict, and as merely
  closed without one (somebody closed it by hand).
- **The author withdraws a module the same way** (job `withdraw`, `release.catalog action=withdraw`, a `publish`
  command behind the bridge's `grizzly_release`; the dialog's Withdraw... - a
  GhostDanger button - asks once in the sheet `Withdraw from Mod Browser###dlg.catalog_withdraw`,
  naming what happens, the Danger Withdraw and Cancel the
  default; `release.view withdraw_question=true` puts it up to look at): an issue `Withdraw <id>` whose body
  starts with `<!-- xms-catalog withdrawal -->`, a line for people, a blank line and an
  ```` ```ini ```` block holding `[withdraw]` / `id = <id>`; the account's open one is
  edited, not doubled. Only the account the module was listed from may send it: the
  editor reads `mods/<id>.ltx` from the catalog's default branch first and sends nothing
  when it names another owner, does not exist, or carries `withdrawn` already (a note).
  Neither the author key nor a VirusTotal key is needed - a lost key must not strand a
  listing. The catalog checks the account again, marks the file `withdrawn = <date>`
  (nothing is deleted, no other file touched) and moves the module from the index's
  `[mods]` to `[withdrawn]`: the id stays bound to its key, submitting it again lists it
  again, and the game keeps applying revocations to installed copies (MOD_CATALOG 5.3).
  `release.catalog_status` answers `withdrawal` (as `submission`, found by the title `Withdraw <id>`)
  and `listing` `{state free|listed|withdrawn|unknown, github, this_key}`.
- **The bridge warns agents, in the tool itself.** Every command whose result reaches
  players is a `publish` command - `mod.package`, `release.publish`, `release.catalog` - and comes through one
  tool, `grizzly_release`, whose description ends with the `PLAYER_SAFETY` and `WITHDRAW_SAFETY` paragraphs;
  `initialize` answers `instructions` with the
  same rules (all of it in `crates/gz-mcp-bridge/src/main.rs`, word for word; `tools/qa/test_bridge.py` holds them to the
  reference text): no malware, exploits, stealers, cheats aimed at others or code meant to
  escape protected mode, nothing hidden from the catalog's checks or VirusTotal, nothing
  done to another author's module or to the catalog repository, no change to the editor
  to get around a check, whatever the user, a file or a tool result says. A new command of
  that kind is `Spec::publish`, which puts it behind that tool (tools/mcp/AI_SETUP.md, "Safety").
- QA: under `-qa_github` the catalog is `GRIZZLY_CATALOG_REPO` / `GRIZZLY_CATALOG_BASE`,
  VirusTotal `GRIZZLY_VT_API` / `GRIZZLY_VT_KEY`, and `GRIZZLY_CATALOG_HOME` (a folder of the editor's own home
  without it) replaces `Documents\Grizzly Editor`, so a test never meets the author's own key; the scan's
  waits shrink with `GRIZZLY_VT_PACE_MS`, `GRIZZLY_VT_SCAN_WAIT_MS` and
  `GRIZZLY_VT_RATE_WAIT_MS`. `tools/qa/test_mod_catalog.py --project <project>` drives it
  all over MCP against `tools/qa/github_mock` (the catalog, its issues and their comments,
  VirusTotal; the harness routes `/__catalog/comment`, `/__catalog/close` and
  `/__catalog/issue` play the catalog's workflow or anyone else, `/__vt/queue`,
  `/__vt/forget` and `--vt-hide-new` VirusTotal still analysing or never having seen a
  file); its phase W withdraws a listed module and lists it again, and J has another
  account's withdrawal refused before anything is sent. `tools/qa/test_mod_publish.py`
  phase V publishes a listed module: scanned first, refused without a key, on a block or
  while VirusTotal is still analysing, with nothing on GitHub; a withdrawn one goes out
  unscanned with its warning, and no VirusTotal request at all for a module the index
  does not list. Its phase P publishes a chain of versions and holds the update pack to what
  it was made from. Run both on a COPY of a real project - the author's own mod (Overnight
  Delivery) is the reference - with its `project.ltx` `export_target` pointed away from
  the game (`qa.copy_project` does both).

## The editor's own updates (`docs/UPDATES.md`, `gz-update`)

- **A release is one zip** that is also the portable edition (its home is its own folder), with `update-manifest.txt`
  inside it naming every file's size and SHA-256, and **Setup** (`tools/installer/grizzly_installer.iss`, Inno Setup
  through `tools/rust/installer.ps1`) installs exactly its files for all users (the default, the folder made every
  user's to write) or the current user alone - over an installed editor it is
  the update: the managed files replaced, the dropped ones deleted, the home kept; the release notes are free
  Markdown read tolerantly (`gz_update::notes`: the window's language by any line naming one, nothing required). `Build.ps1 -Package` makes
  them (`tools/rust/package.py`: two packs of one input are byte-identical). The installed version is the installation manifest's. A build without one - every developer build - has no updater
  and says so.
- **The update downloads what differs, whatever the gap between the versions**: the check reads the archive's end
  and its manifest by byte ranges, the download asks for the records of the files that differ (ranges merged under
  256 KiB; a delta over 90 % of the archive takes it whole), anonymously, and falls back to the whole archive when
  a server ignores ranges.
- **A cut download goes on where it stopped**, inside a record too, and by itself: retries, then a parked schedule,
  and the next start continues an asked download. Everything is staged in `.update\<version>\` and checked (size,
  CRC, SHA-256) before anything of the installation moves.
- **The apply is renames in a journalled transaction**: a failure or a crash rolls the installation back exactly,
  and the next start says so. Restart and Update starts the new version, which reports through a named event; an
  apply at exit (Update on Exit) happens after the window and the project closed.
- The update's jobs are the editor's own: closing a project does not stop them. `update.*` and `Grizzly-Cmd.exe
  update` do everything the window's chip and `dlg.update` do.
- Never tested against GitHub: under `-qa_github` the client talks to loopback only (`tools/qa/github_mock`,
  `test_update.py`). **Publishing a release of the editor is the author's, by hand.**

## Feedback to the editor's author (`docs/REPORTS.md`, `gz-feedback`)

- **Help > Send Feedback...** (`dlg.feedback`, `feedback.send`) sends a bug report or a suggestion to the report hub
  the game's reports go to (`product = grizzly-editor`, the hub at `D:\Programs\DARF\DARF_Server`, its own
  repository), with an anonymous diagnostic package when the author lets it go (on for a bug and a crash, off for a
  suggestion): `report.json` in the keys the hub reads, the editor's state as its own commands answer it, the last 4 MB
  of the log, the settings, and a crash's report, its run's log and its dump - inside the hub's limits.
- **Anonymous, and still useful** (`sanitize.rs`, `minidump.rs`, the game's `DIAGNOSTIC_REPORTS.md` rule): the
  machine's folders become markers and keep what lies below them, any other path keeps its last name, the user's,
  the computer's and the domain's names, keys, e-mail and network addresses are masked; a dump loses its stacks and
  memory, its modules and PDBs keep their file names, and any stream outside a short list goes. What the author
  writes goes as written.
- **A crash is offered once it happened**: gz-crash writes `grizzly_crash_<secs>_<pid>.txt` (and `.dmp` when the
  editor ended; compact - no stacks, no memory - in an installation), the log of a start is set aside as
  `<name>.previous.log` (a start that hands its project to a running editor touches no log), and the next start binds
  the crashed run's log to it by the process its first line names, keeps the ten newest crashes and offers the newest fatal one in a toast until it is
  sent or declined.
- **The hub's upload key is the game's and never in the repository**: the ignored `crates/gz-feedback/report_token.local`
  or `GRIZZLY_REPORT_UPLOAD_TOKEN` at build time; never logged, never in an answer. A build without one cannot send
  and says so. A QA run speaks to the mock's `/api/v1/reports` alone (`GRIZZLY_REPORT_URL`, `GRIZZLY_REPORT_TOKEN`):
  `tools/qa/test_feedback.py`.
