#!/usr/bin/env python3
"""A build runs beside the editor.

Over MCP on a THROW-AWAY COPY of a project, with a gigabyte of payload so that a build takes long enough to look at:

  * while a build copies, the editor answers at once and the Task Center names the job, its steps and how far it is;
  * a second build is refused while one runs;
  * Stop leaves the last build exactly as it was, and no scratch folder beside it;
  * a build reuses what the last one already holds (the very same file on disk) and takes what changed;
  * a module the game holds open is refused with its name, and stays whole;
  * a packaging runs the same way and answers what mod.package answers;
  * the UI's frames keep their own time while a build runs (perf.frames: the frame's work apart from the wait for
    the presentation, View > Real Time on so that the editor draws every frame);
  * T: with a request timeout of 0.3 s (GRIZZLY_MCP_REQUEST_TIMEOUT_MS, an editor started for it) a build is answered
    as still running - ok false, running true, its job and where to follow it, never "editor busy" - and the job
    ends by itself, done, as `jobs` shows.

    python tools/qa/test_build_job.py --project <project> [--only A,C,...] [--shots <folder>]

Each phase stands on its own setup: B, C and D build the module first when no phase before them did.

The target and the release folder are inside the copy: nothing reaches the linked game.
"""
from __future__ import annotations

import base64
import hashlib
import json
import os
import sys
import threading
import time

import qa
from qa import check, cmd


PAYLOAD_FILES = 24
PAYLOAD_MB = 48
PHASES = "ABCDTE"
# the frame's own work while a build runs, mean over the build's frames: measured 3.5-7.8 ms on the reference mod
# (STATE.md, "What the QA pass left, closed"); a frame that waited for vsync does not count
FRAME_WORK_MEAN_MS = 16.0
# and the worst frame of the build: 18.0-46.5 ms measured once tessellation left rayon's global pool (STATE.md, "The
# reviewer's findings, closed"); 36-218 ms before, the UI thread asleep in `par_iter`
FRAME_WORK_MAX_MS = 64.0

def fingerprint(root: str) -> dict[str, str]:
    out = {}
    for base, _, files in os.walk(root):
        for name in files:
            path = os.path.join(base, name)
            with open(path, "rb") as f:
                out[os.path.relpath(path, root)] = hashlib.md5(f.read(1 << 20)).hexdigest() + str(os.path.getsize(path))
    return out


class Job(threading.Thread):
    """A command that answers when its job has ended."""

    def __init__(self, cmd: str, **extra) -> None:
        super().__init__(daemon=True)
        self.cmd, self.extra, self.answer = cmd, extra, {}
        self.start()

    def run(self) -> None:
        self.answer = cmd(self.cmd, timeout=590.0, **self.extra)


# what the editor does by itself beside the build
OWN_JOBS = ("scene_load", "game_library")


def job_row() -> dict:
    rows = cmd("ui.tasks").get("running") or []
    return next((r for r in rows if r.get("key") and not r["key"].startswith(OWN_JOBS)), {})


def wait_for_copy(job: Job) -> dict:
    deadline = time.monotonic() + 60
    while time.monotonic() < deadline and job.is_alive():
        row = job_row()
        # the fraction is the job's and the numbers the card's, each told at its own rate: a row of the copy is
        # one that has both
        if row.get("determinate") and row.get("step") == 1 and row.get("fraction", 0) > 0 and row.get("numbers"):
            return row
        time.sleep(.02)
    return {}


class Run:
    def __init__(self, project: str, game: str, release: str, shots: str | None) -> None:
        self.project, self.game, self.release, self.shots = project, game, release, shots
        self.payload = os.path.join(project, "gamedata", "textures", "qa_job")
        self.module = ""
        self.scratch = os.path.join(game, "modules", ".new")
        self.target = game.replace("\\", "/")
        self.built = False
        # closes the editor and starts it again with these variables (main's)
        self.restart = lambda env: None

    def ensure_built(self) -> None:
        """What B, C and D start from: a module built from the payload as it was written."""
        if not self.built:
            r = cmd("mod.build", target="folder", path=self.target, timeout=590.0)
            self.built = bool(r.get("ok"))
            check(self.built, "the module is built for the phase", json.dumps(r)[:300])

    # ---- A: the editor goes on while a build copies ---------------------------------------------------------------
    def a(self) -> None:
        cmd("ui.tab", action="open", doc="level")
        cmd("viewport.view", real_time=True)
        cmd("perf.frames")
        job = Job("mod.build", target="folder", path=self.target)
        row = wait_for_copy(job)
        check(bool(row), "A the Task Center follows the build's copying", json.dumps(job_row())[:300])
        check("Check, Copy, Install" == row.get("steps"), "A it names the steps", json.dumps(row)[:300])
        check(" of " in row.get("numbers", "") and "files" in row.get("numbers", ""), "A it says how far in bytes and files",
              json.dumps(row)[:300])
        refused = cmd("mod.build", target="folder", path=self.target) if job.is_alive() else {"error": "the build ended first"}
        check("running" in refused.get("error", ""), "A a second build is refused while one runs", json.dumps(refused)[:300])
        worst = 0.0
        copying = 0
        while job.is_alive() and copying < 60:
            began = time.monotonic()
            cmd("ping", timeout=30)
            worst = max(worst, time.monotonic() - began)
            copying += 1
            time.sleep(.05)
        check(worst < .75, f"A a command is answered at once while it copies ({worst * 1000:.0f} ms at worst, {copying} asked)", timing=True)
        if job.is_alive() and self.shots:
            cmd("ui.popup", show="tasks")
            pic = cmd("shot.window")
            if pic.get("png_base64"):
                os.makedirs(self.shots, exist_ok=True)
                with open(os.path.join(self.shots, "job_card.png"), "wb") as f:
                    f.write(base64.b64decode(pic["png_base64"]))
        job.join()
        pacing = cmd("perf.frames")
        cmd("viewport.view", real_time=False)
        work = pacing.get("frame_work_ms") or {}
        check(pacing.get("sampled_frames", 0) > 0 and work.get("mean", 99.0) < FRAME_WORK_MEAN_MS
              and work.get("max", 999.0) < FRAME_WORK_MAX_MS,
              "A the frames keep their own time during the build (%s frames, work mean %s ms, p95 %s, max %s; wait max %s)"
              % (pacing.get("sampled_frames"), work.get("mean"), work.get("p95"), work.get("max"),
                 (pacing.get("frame_wait_ms") or {}).get("max")), json.dumps(pacing)[:400], timing=True)
        check(job.answer.get("ok") and job.answer.get("files", 0) >= PAYLOAD_FILES, "A the build answers when it has ended",
              json.dumps(job.answer)[:300])
        check(not os.path.exists(self.scratch), "A it leaves no scratch folder beside the module")
        self.built = bool(job.answer.get("ok"))

    # ---- B: Stop ----------------------------------------------------------------------------------------------------
    def b(self) -> None:
        self.ensure_built()
        before = fingerprint(self.module)
        for i in range(PAYLOAD_FILES):
            with open(os.path.join(self.payload, f"p_{i:02}.dat"), "r+b") as f:
                f.write((i + 1000).to_bytes(4, "little"))
        job = Job("mod.build", target="folder", path=self.target)
        check(bool(wait_for_copy(job)), "B the changed files are being copied")
        running = [j for j in cmd("job.list", running=True).get("jobs", []) if j.get("kind") == "build"] or cmd("job.list", running=True).get("jobs", [])
        stopped = cmd("job.stop", job=running[0].get("id")) if running else {"ok": False, "error": "no job runs"}
        job.join()
        check(stopped.get("ok") and job.answer.get("code") == "cancelled", "B Stop ends the build", json.dumps(job.answer)[:300])
        check(fingerprint(self.module) == before, "B the last build is exactly as it was")
        check(not os.path.exists(self.scratch), "B and nothing is left beside it")
        # the payload as it was written: the next phase starts from it
        for i in range(PAYLOAD_FILES):
            with open(os.path.join(self.payload, f"p_{i:02}.dat"), "r+b") as f:
                f.write(i.to_bytes(4, "little"))

    # ---- C: what the last build holds is not written again ----------------------------------------------------------
    def c(self) -> None:
        self.ensure_built()
        built = cmd("mod.build", target="folder", path=self.target, timeout=590.0)
        check(built.get("ok"), "C a build after that goes through", json.dumps(built)[:300])
        again_ids = {n: os.stat(os.path.join(self.module, n)).st_ino for n in fingerprint(self.module) if n.endswith(".dat")}
        with open(os.path.join(self.payload, "p_05.dat"), "r+b") as f:
            f.write(b"NEW!")
        began = time.monotonic()
        built = cmd("mod.build", target="folder", path=self.target, timeout=590.0)
        spent = time.monotonic() - began
        rel = os.path.join("gamedata", "textures", "qa_job", "p_05.dat")
        now = {n: os.stat(os.path.join(self.module, n)).st_ino for n in again_ids}
        same = sum(1 for n in again_ids if n != rel and now[n] == again_ids[n])
        check(built.get("ok") and same == len(again_ids) - 1, f"C it reuses the {same} unchanged files ({spent:.1f} s)",
              json.dumps(built)[:200])
        with open(os.path.join(self.module, rel), "rb") as f:
            check(f.read(4) == b"NEW!", "C and takes the changed one")

    # ---- D: a module the game holds -----------------------------------------------------------------------------------
    def d(self) -> None:
        self.ensure_built()
        rel = os.path.join("gamedata", "textures", "qa_job", "p_05.dat")
        before = fingerprint(self.module)
        held = open(os.path.join(self.module, rel), "rb")
        try:
            refused = cmd("mod.build", target="folder", path=self.target, timeout=590.0)
        finally:
            held.close()
        check("in use" in refused.get("error", ""), "D a module in use is refused and named", json.dumps(refused)[:300])
        check(fingerprint(self.module) == before and not os.path.exists(self.scratch), "D and it stays whole")

    # ---- E: a packaging --------------------------------------------------------------------------------------------
    # ---- T: a request past its timeout names the job that goes on ----------------------------------------------------
    def t(self) -> None:
        self.restart({"GRIZZLY_MCP_REQUEST_TIMEOUT_MS": "300"})
        try:
            target = os.path.join(os.path.dirname(self.game), "game_t").replace("\\", "/")
            began = time.monotonic()
            a = cmd("mod.build", target="folder", path=target, timeout=60)
            took = time.monotonic() - began
            jobs = a.get("jobs") or [{}]
            check(a.get("ok") is False and a.get("running") is True and jobs[0].get("kind") == "build"
                  and "job.wait" in (a.get("follow") or []) and "busy" not in a.get("error", ""),
                  "T a build past the 0.3 s timeout is answered as still running, naming its job (%.2f s)" % took,
                  json.dumps(a)[:400])
            check(a.get("error", "").startswith("mod.build is still running") and "not its result" in a.get("error", ""),
                  "T its error says so in words", a.get("error", ""))
            job_id = jobs[0].get("id")
            deadline = time.monotonic() + 240
            info = {}
            while time.monotonic() < deadline:
                info = next((j for j in cmd("job.list").get("jobs", []) if j.get("id") == job_id), {})
                if info.get("state") != "running":
                    break
                time.sleep(0.2)
            check(info.get("state") == "done", "T the job ends by itself, done, as jobs shows", json.dumps(info)[:300])
            quick = cmd("mod.info")
            check(quick.get("ok") and "running" not in quick, "T a command that ends in time answers as before",
                  json.dumps(quick)[:200])
        finally:
            self.restart({})

    def e(self) -> None:
        # a few files are enough for a packing step to be seen: random payload only costs the zip its time
        for i in range(4, PAYLOAD_FILES):
            p = os.path.join(self.payload, f"p_{i:02}.dat")
            if os.path.exists(p):
                os.remove(p)
        job = Job("mod.package", path=self.release.replace("\\", "/"), requires_game="")
        seen_pack = False
        worst = 0.0
        while job.is_alive():
            began = time.monotonic()
            row = job_row()
            worst = max(worst, time.monotonic() - began)
            seen_pack |= row.get("step") == 2 and "Pack" in row.get("steps", "")
            time.sleep(.05)
        job.join()
        check(job.answer.get("ok") and job.answer.get("packages"), "E the packaging answers as it always did",
              json.dumps(job.answer)[:300])
        check(seen_pack, "E the Task Center follows it to its packing step")
        check(worst < .75, f"E a command is answered at once while it packs ({worst * 1000:.0f} ms at worst)", timing=True)
        names = os.listdir(os.path.join(self.project, "temp")) if os.path.isdir(os.path.join(self.project, "temp")) else []
        check(not [n for n in names if n.startswith("release_stage_")], "E its stage is gone", str(names))


def run(ctx: qa.Run) -> None:
    only = [p for p in PHASES if p in (ctx.only.replace(",", "").upper() or PHASES)]
    project = ctx.project
    game = os.path.join(ctx.work, "game")
    release = os.path.join(ctx.work, "release")
    payload = os.path.join(project, "gamedata", "textures", "qa_job")
    os.makedirs(payload)
    # only the phases that copy need the gigabyte: a packaging alone gets the two files it packs
    files = PAYLOAD_FILES if set(only) - {"E"} else 0
    block = os.urandom(PAYLOAD_MB << 20)
    for i in range(files):
        with open(os.path.join(payload, f"p_{i:02}.dat"), "wb") as f:
            f.write(i.to_bytes(4, "little") + block)
    qa.mark("payload")
    # shown, never activated: a hidden editor draws no frame by itself, and A times the frames
    ed = qa.Editor(project, visible=True).start()
    try:
        run_ = Run(project, game, release, ctx.shots)

        def restart(env: dict) -> None:
            ed.close()
            ed.env = dict(env)
            ed.start()

        run_.restart = restart
        run_.module = os.path.join(game, "modules", cmd("mod.info").get("manifest", {}).get("id"))
        for p in only:
            t = time.monotonic()
            getattr(run_, p.lower())()
            print("TIME phase %s %.1f s" % (p, time.monotonic() - t), flush=True)
    finally:
        ed.close()


def main() -> int:
    return qa.suite("BUILD JOB", run, doc=__doc__, ignore=(".git", "releases", "temp", "logs", "backup", "preview.png"),
                    phases=PHASES)


if __name__ == "__main__":
    sys.exit(main())
