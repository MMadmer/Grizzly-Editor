#!/usr/bin/env python3
"""The voxel terrain of a level of the module's own, over MCP on a THROW-AWAY COPY of a project whose game makes such
ground (the linked game states `voxel-terrain`; a machine without one notes it and checks nothing). The game is only
ever read.

  A  a height map becomes the ground: a 16-bit PNG made here is imported with a low and a high height into a new scene
     (scene.voxels action=import), its copy lies in the scene's folder, the .scene says version 3, voxels.lua is text
     that names the picture; the heights asked of the scene are the picture's; the same map as raw numbers makes the
     same ground; a picture that changed makes the ground again by itself
  B  edits as text: a line written into voxels.lua by hand moves the ground, an undo step takes it back; a hill, a
     road, a dug cave (a ray finds its ceiling and its floor), one edit a call; an edit that does not read is S231 at
     its line and costs nothing else, and it stays in the file
  C  what does not go: a second voxel terrain, one over a level of the game (S234), a map without `low`
  D  the sculpt mode's surface: the mode, the brush's settings, the panel, pictures of the ground (shot.map, shot.scene,
     shot.viewport), Save As takes the pictures along
  E  the level build: level.build from nothing writes level.voxels, level.ai with a node for every cell, the graph and
     the spawn; level.inspect reads them back; nothing is stale after it; a stroke far from every object leaves the
     geometry and the light fresh; the terrain gone, its file goes with the next build; a level that is a terrain alone
     builds
  F  what ships: a module build carries level.voxels and no file of the scene

    python tools/qa/test_voxels.py --project D:\\XFinedProjects\\Test [--only A,B] [--shots <folder>]
"""
from __future__ import annotations

import math
import os
import shutil
import struct
import sys
import zlib

import qa
from qa import check, cmd, short

PHASES = "ABCDEF"
SCENE = "rawdata/levels/qa_voxels.scene"
LEVEL = "qa_voxels"
SIDE = 257
LOW, HIGH = -10.0, 40.0


class Ctx:
    project = ""
    work = ""
    shots: str | None = None


CTX = Ctx()


def folder() -> str:
    return os.path.join(CTX.project, "rawdata", "levels", "qa_voxels")


def voxels_lua() -> str:
    return os.path.join(folder(), "voxels.lua")


def height(i: int, j: int, side: int = SIDE) -> float:
    """The map's height at a pixel, 0 to 1: two hills and a valley, smooth enough for half-metre voxels."""
    x, y = i / (side - 1) * 2 - 1, j / (side - 1) * 2 - 1
    return 0.35 + 0.3 * math.exp(-((x - 0.4) ** 2 + (y - 0.3) ** 2) * 6) + 0.2 * math.exp(
        -((x + 0.5) ** 2 + (y + 0.2) ** 2) * 8) - 0.15 * math.exp(-(x + y) ** 2 * 10)


def png16(path: str, side: int = SIDE, lift: float = 0.0) -> None:
    """A 16-bit grey PNG of `height`, written here: no picture library."""
    rows = bytearray()
    for j in range(side):
        rows.append(0)
        for i in range(side):
            rows += struct.pack(">H", min(65535, max(0, round((height(i, j, side) + lift) * 65535))))

    def chunk(kind: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", side, side, 16, 0, 0, 0, 0))
                + chunk(b"IDAT", zlib.compress(bytes(rows), 6)) + chunk(b"IEND", b""))


def raw16(path: str, side: int = SIDE) -> None:
    with open(path, "wb") as f:
        for j in range(side):
            f.write(struct.pack("<%dH" % side, *(round(height(i, j, side) * 65535) for i in range(side))))


def ground(points: list[tuple[float, float]]) -> list[float | None]:
    """The height of the ground under places of the world."""
    a = cmd("scene.query", action="ground", positions=[[x, 0.0, z] for x, z in points], top=True)
    return [p.get("floor") for p in a.get("points") or []] or [None] * len(points)


def wanted(x: float, z: float) -> float:
    """What the map says of a place: its middle pixel over the terrain's middle, its top row at +z."""
    half = (SIDE - 1) / 2
    return LOW + height(round(x + half), round(half - z)) * (HIGH - LOW)


def new_scene(path: str = SCENE) -> bool:
    a, s = cmd("scene.new", discard=True), cmd("scene.save", path=path)
    return check(a.get("ok") and s.get("ok"), "a new scene", short([a, s]))


def undo() -> None:
    a = cmd("doc.undo", doc="level")
    if not a.get("ok"):
        check(False, "the last step is taken back", short(a))


def info(**kw) -> dict:
    return cmd("scene.voxels", **kw)


PLACES = [(0.0, 0.0), (50.0, 37.0), (-64.0, 25.0), (30.0, -30.0), (-100.0, -100.0), (90.0, 90.0)]


def run_import() -> None:
    if not new_scene():
        return
    picture = os.path.join(CTX.work, "valley.png")
    png16(picture)
    a = cmd("scene.voxels", action="import", file=picture, low=LOW, high=HIGH, cell=1.0)
    check(a.get("ok"), "a 16-bit PNG is laid as the ground", short(a))
    s = cmd("scene.save")
    check(s.get("ok"), "the scene is saved", short(s))
    check(os.path.isfile(os.path.join(folder(), "valley.png")), "the picture lies in the scene's folder",
          ", ".join(os.listdir(folder())) if os.path.isdir(folder()) else "no folder")
    head = qa.read(os.path.join(CTX.project, SCENE))
    check("scene = 3" in head, "the .scene says version 3", head[:80])
    text = qa.read(voxels_lua())
    check('op = "heightmap"' in text and "valley.png" in text and len(text) < 4000,
          "voxels.lua is text that names the picture (%d bytes)" % len(text), text[:300])
    got = ground(PLACES)
    off = [abs(g - wanted(x, z)) if g is not None else 999.0 for g, (x, z) in zip(got, PLACES)]
    check(len(got) == len(PLACES) and max(off) < 0.2, "the ground stands at the picture's heights (%.3f m at most off)"
          % max(off or [999.0]), short({"got": got, "want": [round(wanted(x, z), 2) for x, z in PLACES]}))
    i = info()
    print("INFO " + short({k: v for k, v in i.items() if k != "edits"}, 600), flush=True)
    check(i.get("total") == 1 and not i.get("left_out") and not i.get("missing") and i.get("size") == [256, 256],
          "scene.voxels says what the terrain is", short(i))
    # the same map as raw numbers
    raw = os.path.join(CTX.work, "valley.r16")
    raw16(raw)
    a = cmd("scene.voxels", action="import", file=raw, low=LOW, high=HIGH, cell=1.0, index=1)
    again = ground(PLACES)
    check(a.get("ok") and again == got, "the same map as raw numbers makes the same ground", short([got, again, a]))
    undo()
    check(ground(PLACES) == got, "undo puts the picture's ground back")
    # another map of the whole ground takes the place of the one there is, as one step
    a = cmd("scene.voxels", action="import", file=raw, low=LOW, high=HIGH + 20.0, cell=1.0)
    higher = ground(PLACES)
    check(a.get("ok") and a.get("total") == 1 and higher[0] > got[0], "a second map of all of it replaces the first", short(a))
    undo()
    check(ground(PLACES) == got and info().get("total") == 1, "and one undo takes it back")
    # the picture painted over by another program
    cmd("scene.save")
    png16(os.path.join(folder(), "valley.png"), lift=0.1)
    lifted = qa.until(lambda: (lambda g: g if g and g[0] is not None and g[0] > got[0] + 4 else None)(ground(PLACES)), 15)
    check(bool(lifted) and abs(lifted[0] - got[0] - 5.0) < 0.2, "a picture that changed makes the ground again by itself",
          short([got, lifted]))
    png16(os.path.join(folder(), "valley.png"))
    back = qa.until(lambda: ground(PLACES) == got, 15)
    check(back, "and the picture put back, the ground it made")


def insert_edit(line: str) -> None:
    """A line written at the end of the edits, the way an agent does it."""
    text = qa.read(voxels_lua())
    at = text.rindex("heightmap")
    end = text.index("\n", text.index("}", at)) + 1
    qa.write(voxels_lua(), text[:end] + "        " + line + "\n" + text[end:])


def run_edits() -> None:
    before = ground([(0.0, 0.0), (60.0, 0.0)])
    insert_edit('{ op = "flatten", at = { 0, 0 }, radius = 12, falloff = 6, height = 25 },')
    flat = qa.until(lambda: (lambda g: g if g[0] is not None and abs(g[0] - 25) < 0.1 else None)(
        ground([(0.0, 0.0), (60.0, 0.0)])), 15)
    check(bool(flat) and flat[1] == before[1], "a line written by hand flattens the ground there and nowhere else",
          short([before, flat, info(limit=5)]))
    undo()
    check(ground([(0.0, 0.0), (60.0, 0.0)]) == before, "an undo step takes it back")
    cmd("doc.redo", doc="level")
    adds = [{"op": "raise", "at": [60, 0], "radius": 10, "falloff": 8, "amount": 6},
            {"op": "ramp", "path": [[-100, 4, -60], [0, 6, -70], [100, 5, -60]], "radius": 4, "falloff": 6}]
    for e in adds:
        a = cmd("scene.voxels", action="add", edits=[e])
        check(a.get("ok"), "an edit is added: " + e["op"], short(a))
    g = ground([(60.0, 0.0), (0.0, -70.0)])
    check(abs(g[0] - before[1] - 6) < 0.15 and abs(g[1] - 6) < 0.15, "a hill stands 6 m higher, a road lies at its height",
          short([before, g]))
    # a cave through the hill: the ground above stays, a ray down inside meets its floor, one up its ceiling
    top = g[0]
    y = top - 8
    a = cmd("scene.voxels", action="add", edits=[{"op": "dig", "path": [[40, y, 0], [80, y, 0]], "radius": 2.5}])
    check(a.get("ok") and abs(ground([(60.0, 0.0)])[0] - top) < 0.05, "a cave is dug, the hill over it stands", short(a))
    down = cmd("scene.query", action="ray", **{"from": [60, y, 0], "to": [60, y - 20, 0]})
    up = cmd("scene.query", action="ray", **{"from": [60, y, 0], "to": [60, y + 20, 0]})
    d, u = (r.get("hit") or {} for r in (down, up))
    check(abs((d.get("distance") or 0) - 2.5) < 0.2 and abs((u.get("distance") or 0) - 2.5) < 0.2,
          "its floor and its ceiling are 2.5 m from its axis", short([down, up]))
    n = info()["total"]
    check(n == 5, "every call added one edit (%d)" % n)
    check(cmd("scene.save").get("ok"), "saved")
    # an edit nobody knows
    text = qa.read(voxels_lua())
    insert_edit('{ op = "melt", at = { 0, 0 }, radius = 3 },')
    seen = qa.until(lambda: (lambda i: i if i.get("total") == n + 1 else None)(info()), 15) or {}
    left = seen.get("left_out") or []
    check(len(left) == 1 and "melt" in str(left), "an edit that does not read is left out with its reason", short(seen.get("left_out")))
    check(abs(ground([(60.0, 0.0)])[0] - top) < 0.05, "the rest of the ground stands")
    found = cmd("asset.check", path=SCENE)
    rows = [p for p in found.get("problems") or [] if p.get("code") == "S231"]
    check(len(rows) == 1 and rows[0].get("line"), "asset.check says S231 at its line", short(found))
    qa.write(voxels_lua(), text)
    qa.until(lambda: info().get("total") == n, 15)


def run_refusals() -> None:
    a = cmd("scene.place", kind="voxels", position=[0, 0, 0])
    check(not a.get("ok"), "a second voxel terrain is refused", short(a))
    a = cmd("scene.voxels", action="import", file=os.path.join(CTX.work, "valley.png"), high=10)
    check(not a.get("ok") and "low" in str(a.get("error")), "a map of shares without its low is refused", short(a))
    a = cmd("scene.voxels", action="import", file=os.path.join(CTX.work, "nothing.png"), low=0, high=10)
    check(not a.get("ok"), "a picture that is not there is refused: " + short(a.get("error"), 120))
    other = os.path.join(CTX.work, "elsewhere.png")
    png16(other)
    a = cmd("scene.voxels", action="import", file=other, low=0, high=10, index=99)
    check(not a.get("ok") and not os.path.exists(os.path.join(folder(), "elsewhere.png")),
          "a place among the edits that is not there is refused before the picture is copied", short(a))
    # over a level of the game there is none: the file says so at its line
    lone = "rawdata/levels/qa_over.scene"
    qa.write(os.path.join(CTX.project, lone), 'return {\n  scene = 3,\n  base = "l01_escape",\n}\n')
    os.makedirs(os.path.join(CTX.project, "rawdata", "levels", "qa_over"), exist_ok=True)
    shutil.copyfile(voxels_lua(), os.path.join(CTX.project, "rawdata", "levels", "qa_over", "voxels.lua"))
    found = qa.until(lambda: [p for p in cmd("asset.check", path=lone).get("problems") or [] if p.get("code") == "S234"], 20)
    check(bool(found) and found[0].get("line"), "asset.check says S234 at its line for one over a level of the game", short(found))


def run_surface() -> None:
    a = cmd("scene.mode", mode="sculpt")
    check(a.get("ok"), "the sculpt mode is on", short(a))
    v = cmd("viewport.view", sculpt_tool="dig", sculpt_radius=4.0, sculpt_strength=0.5)
    s = v.get("sculpt") or {}
    check(s.get("tool") == "dig" and s.get("radius") == 4.0 and s.get("strength") == 0.5, "the brush takes its settings",
          short(v))
    l = cmd("level.view")
    check("sculpt" in str(l).lower(), "level.view says the Sculpt panel", short(l, 200))
    m = cmd("shot.map", area=[-128, -128, 128, 128])
    check(m.get("ok") and any(r.get("object") == info().get("name") for r in m.get("legend") or []), "shot.map shows the terrain",
          short({k: v for k, v in m.items() if k != "png_base64"}))
    keep("map.png", m)
    for name, args in (("scene_iso.png", {"position": [-150, 90, -150], "target": [20, 0, 20]}),
                       ("scene_top.png", {"view": "top", "area": [-128, -128, 128, 128]})):
        p = cmd("shot.scene", **args)
        check(p.get("ok") and (p.get("triangles") or 0) > 1000, "shot.scene draws the ground (%s triangles)"
              % p.get("triangles"), short({k: v for k, v in p.items() if k != "png_base64"}))
        keep(name, p)
    p = cmd("shot.viewport", position=[-150, 90, -150], target=[20, 0, 20], timeout=120)
    check(p.get("ok"), "shot.viewport draws the ground", short({k: v for k, v in p.items() if k != "png_base64"}))
    keep("viewport.png", p)
    w = cmd("shot.window")
    keep("window.png", w)
    d = cmd("ui.dialog", action="open", id="heightmap")
    check(d.get("ok"), "Import Height Map opens", short(d))
    keep("dialog.png", cmd("shot.window"))
    cmd("ui.dialog", action="close", id="heightmap")
    cmd("scene.mode", mode="select")
    # another name: the picture goes along
    a = cmd("scene.save", path="rawdata/levels/qa_voxels_copy.scene")
    there = os.path.join(CTX.project, "rawdata", "levels", "qa_voxels_copy", "valley.png")
    check(a.get("ok") and os.path.isfile(there), "Save As takes the pictures along", short(a))
    taken = os.path.join(CTX.project, "rawdata", "levels", "qa_voxels_taken")
    os.makedirs(taken, exist_ok=True)
    with open(os.path.join(taken, "valley.png"), "wb") as f:
        f.write(b"somebody else's picture")
    a = cmd("scene.save", path="rawdata/levels/qa_voxels_taken.scene")
    check(not a.get("ok") and "valley.png" in str(a.get("error")) and not os.path.exists(taken + ".scene"),
          "Save As over another picture of the name is refused and names it", short(a))
    a = cmd("viewport.view", drop_stroke=True)
    check(a.get("ok"), "with no stroke under way there is none to drop", short(a))
    cmd("scene.open", path=SCENE, discard=True)


def keep(name: str, answer: dict) -> None:
    if CTX.shots and answer.get("png_base64"):
        with open(os.path.join(CTX.shots, name), "wb") as f:
            f.write(qa.png_of(answer))


def stations(level: str) -> bool:
    """What a level needs to be played: an actor, a graph point and a few objects on the ground."""
    y = ground([(0.0, 0.0), (6.0, 4.0), (10.0, -6.0)])
    steps = [("scene.place", {"kind": "spawn", "section": "actor", "position": [0, y[0] + 0.1, 0]}),
             ("scene.place", {"kind": "spawn", "section": "graph_point", "position": [6, y[1] + 0.1, 4]}),
             ("scene.set", {"world": True, "set": {"level.path": level, "build.quality": "custom", "build.sky_quality": 0,
                                                   "build.sun_quality": 0, "build.pixels_per_meter": 1}})]
    for name, args in steps:
        a = cmd(name, **args)
        if not check(a.get("ok"), "%s %s" % (name, args.get("section") or "the world"), short(a)):
            return False
    return True


def box_asset(name: str = "qa_house", size: str = "6, 4, 8") -> str:
    """A box for the level's static geometry: a model asset written as text."""
    rel = "models/%s.meshasset" % name
    path = os.path.join(CTX.project, "models", "%s.meshasset" % name)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    qa.write(path, 'return {\n  mesh = 1,\n  name = "%s",\n  kind = "static",\n'
                   '  surfaces = { { name = "wall", texture = "grnd\\\\grnd_rocks_02" } },\n'
                   '  parts = { { shape = "box", size = { %s }, pos = { 0, 0, 0 }, surface = "wall" } },\n}\n' % (name, size))
    return rel


def build(text: str) -> dict:
    done = cmd("level.build", timeout=280)
    check(done.get("ok"), text, short({k: v for k, v in done.items() if k != "ran"}))
    return {r.get("step"): r for r in done.get("ran") or []}


def states() -> dict:
    st = cmd("level.status", timeout=120)
    return {s.get("step"): s.get("state") for s in st.get("steps") or []}


def run_build() -> None:
    if not stations(LEVEL):
        return
    rel = box_asset()
    y = ground([(20.0, 10.0)])[0]
    a = cmd("scene.place", kind="object", ref=rel, name="qa_house", position=[20, y, 10])
    check(a.get("ok"), "a house stands on the ground", short(a))
    check(cmd("scene.save").get("ok"), "saved")
    ran = build("the level is built")
    check("voxels" in ran and "ai_map" in ran and "light" in ran, "every step ran: " + ", ".join(ran), short(ran))
    for name, r in ran.items():
        print("STEP %s %s s" % (name, r.get("seconds")), flush=True)
    out = os.path.join(CTX.project, "gamedata", "levels", LEVEL)
    have = sorted(os.listdir(out)) if os.path.isdir(out) else []
    check(all(n in have for n in ("level.voxels", "level.ai", "level.cform", "level", "level.geom")),
          "the level's files are there", ", ".join(have))
    with open(os.path.join(out, "level.voxels"), "rb") as f:
        check(f.read(4) == b"GVOX", "level.voxels is the game's file (%d KB)"
              % (os.path.getsize(os.path.join(out, "level.voxels")) // 1024))
    v = cmd("level.inspect", level=LEVEL, part="voxels")
    check(v.get("ok"), "level.inspect part=voxels", short(v))
    ai = cmd("level.inspect", level=LEVEL, part="ai_map")
    check(ai.get("ok") and (ai.get("spares") or 0) >= 0 and (ai.get("nodes") or ai.get("count") or 0) > 1000,
          "level.ai holds a node for every cell", short(ai))
    s = states()
    stale = {k: v for k, v in s.items() if v in ("stale", "never")}
    check(not stale, "nothing is stale after the build", short(s))
    # a stroke far from the house: the geometry and the light stay
    a = cmd("scene.voxels", action="add", edits=[{"op": "raise", "at": [-110, -110], "radius": 5, "falloff": 4, "amount": 2}])
    s = states()
    check(a.get("ok") and s.get("voxels") == "stale" and s.get("ai_map") == "stale" and s.get("geometry") == "fresh"
          and s.get("light") == "fresh", "a stroke far from every object leaves the geometry and the light fresh", short(s))
    cmd("scene.voxels", action="add", edits=[{"op": "raise", "at": [24, 14], "radius": 5, "falloff": 4, "amount": 2}])
    s = states()
    check(s.get("light") == "stale" and s.get("geometry") == "fresh", "one beside the house makes the light stale", short(s))
    undo()
    undo()
    s = states()
    check(s.get("voxels") == "fresh" and s.get("light") == "fresh", "undone, all is fresh again", short(s))
    # the terrain alone
    cmd("scene.delete", objects=["qa_house"])
    cmd("scene.save")
    ran = build("a level that is a voxel terrain alone is built")
    check(os.path.getsize(os.path.join(out, "level.cform")) > 0, "its collision file is there", ", ".join(ran))
    # gone
    floor = ground([(0.0, 0.0)])[0]
    cmd("scene.delete", objects=[info().get("name")])
    cmd("scene.place", kind="object", ref=box_asset("qa_floor", "40, 1, 40"), name="qa_floor", position=[0, floor - 1, 0])
    cmd("scene.place", kind="spawn", section="graph_point", position=[6, floor + 0.1, 4])
    s = states()
    check(s.get("voxels") == "not_needed", "without the terrain its step has nothing to make", short(s))
    before = os.path.isfile(os.path.join(out, "level.voxels"))
    build("the level is built without it")
    left = [f for f in ("level.voxels", "build.ground") if os.path.exists(os.path.join(out, f))]
    check(before and not left, "and what an earlier build made of it is gone", ", ".join(left) or "nothing was there before")
    cmd("scene.open", path=SCENE, discard=True)
    build("and opened with it again, the level has its ground back")


def run_ships() -> None:
    target = os.path.join(CTX.work, "built")
    os.makedirs(target, exist_ok=True)
    a = cmd("mod.build", target="folder", path=target.replace("\\", "/"), timeout=280)
    if not check(a.get("ok"), "the module is built to a folder", short(a)):
        return
    files = [os.path.relpath(os.path.join(d, n), target).lower() for d, _, names in os.walk(target) for n in names]
    check(any(f.endswith("levels\\%s\\level.voxels" % LEVEL) for f in files), "level.voxels ships", short(files[:10]))
    bad = [f for f in files if f.endswith((".scene", "voxels.lua", "valley.png", "build.ground", "build.prj"))
           or "\\rawdata\\levels\\" in f]
    check(not bad, "no file of the scene ships", short(bad))


def run(ctx: qa.Run) -> None:
    CTX.project, CTX.work, CTX.shots = ctx.project, ctx.work, ctx.shots
    if CTX.shots:
        os.makedirs(CTX.shots, exist_ok=True)
    ed = qa.Editor(ctx.project).start()
    try:
        game = cmd("game.info")
        if "voxel-terrain" not in (game.get("abilities") or []):
            print("NOTE the linked game makes no voxel terrain: nothing to check against", flush=True)
            check(True, "the suite ran (no game to check against)")
            return
        qa.run_phases({"A": run_import, "B": run_edits, "C": run_refusals, "D": run_surface, "E": run_build,
                       "F": run_ships}, ctx.only, {"B": "A", "C": "A", "D": "A", "E": "A", "F": "E"})
    finally:
        ed.close()


def main() -> int:
    return qa.suite("VOXEL TERRAIN", run, doc=__doc__, phases=PHASES)


if __name__ == "__main__":
    sys.exit(main())
