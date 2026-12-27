#!/usr/bin/env python3
"""Converts user-provided Asphalt 8 music (.mpc) into low-bitrate AAC for the Mini App playlist."""
import glob
import json
import os
import re
import subprocess
import sys

SRC = "/tmp/a8work/music"
TEXTS = "/tmp/a8work/ru_texts.json"
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "web", "public", "assets", "music")


def load_titles():
    d = json.load(open(TEXTS, encoding="utf-8"))
    rank = {k: i for i, (k, _) in enumerate(sorted(d["keys"].items(), key=lambda kv: kv[1]))}
    out = {}
    for k in d["keys"]:
        if k.startswith("STR_SONG_"):
            out[k[9:].lower()] = d["vals"][rank[k]]
    return out


ARTISTS = [
    ("breton_", "Breton"),
    ("celldweller_", "Celldweller"),
    ("dj_dubai_", "DJ Dubai"),
    ("dj_gontran_", "DJ Gontran"),
    ("krubb_wenkroist_", "Krubb Wenkroist"),
    ("two_mics_", "Two Mics"),
]
SMALL = {"the", "of", "and", "at", "to", "in", "on", "a"}


def split_title(raw, stem):
    m = re.match(r'^["«](.+?)["»]\s*(?:\([^)]*\)\s*)?(?:ft\.\s*[^-–]+)?[-–]\s*(.+)$', raw.strip())
    if m:
        return m.group(1).strip(), m.group(2).strip()
    if raw:
        return raw.strip(), ""
    slug = stem.replace("m_", "", 1)
    artist = ""
    for prefix, name in ARTISTS:
        if slug.startswith(prefix):
            artist = name
            slug = slug[len(prefix):]
            break
    words = slug.split("_")
    title = " ".join(w if i and w in SMALL else w.capitalize() for i, w in enumerate(words) if w)
    return title, artist


def main():
    force = "--force" in sys.argv
    os.makedirs(OUT, exist_ok=True)
    titles = load_titles()
    files = sorted(glob.glob(os.path.join(SRC, "*.mpc")))
    manifest = []
    for i, src in enumerate(files):
        stem = os.path.splitext(os.path.basename(src))[0]
        slug = stem[2:] if stem.startswith("m_") else stem
        dst = os.path.join(OUT, slug + ".m4a")
        if force or not os.path.exists(dst):
            subprocess.run(
                ["ffmpeg", "-y", "-v", "error", "-i", src, "-c:a", "aac", "-b:a", "48k", "-ar", "32000", "-ac", "2",
                 "-movflags", "+faststart", dst],
                check=True,
            )
        raw = titles.get(stem.lower(), "")
        title, artist = split_title(raw, stem)
        manifest.append({"id": i, "title": title, "artist": artist, "file": slug + ".m4a"})
        print(f"{i:2d} {slug:48s} {os.path.getsize(dst)/1024:6.0f}KB  {title} — {artist}", flush=True)
    json.dump({"tracks": manifest}, open(os.path.join(OUT, "manifest.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    print(f"tracks={len(manifest)} total={sum(os.path.getsize(os.path.join(OUT, t['file'])) for t in manifest)/1048576:.1f}MB")


if __name__ == "__main__":
    main()
