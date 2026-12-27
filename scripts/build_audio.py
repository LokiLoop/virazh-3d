#!/usr/bin/env python3
"""Builds web/public/assets/audio from user-provided Asphalt 8 files.

Sources are not stored in the repo:
  --obb  main.sa2.Asphalt8.obb  (ZIP with sounds/sfx_*.wav)
  --apk  Asphalt 8 APK          (contains res/raw/*_ost.mp3)

Requires ffmpeg. Output: music.mp3, <cue>.mp3, manifest.json.
"""
import argparse
import json
import shutil
import subprocess
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "web" / "public" / "assets" / "audio"

# cue id -> (source wav inside OBB, max duration seconds or None, bitrate)
SFX = {
    "countdown_3": ("sfx_countdown_3.wav", None, "64k"),
    "countdown_2": ("sfx_countdown_2.wav", None, "64k"),
    "countdown_1": ("sfx_countdown_1.wav", None, "64k"),
    "countdown_go": ("sfx_countdown_go.wav", None, "64k"),
    "coin": ("sfx_ui_roll_counter.wav", None, "64k"),
    "near_miss": ("sfx_passby_oncoming_car_01.wav", None, "64k"),
    "sector": ("sfx_goal_completed_stamp.wav", 1.4, "64k"),
    "nitro_start": ("sfx_boost_na.wav", None, "80k"),
    "nitro_perfect": ("sfx_nitro_special.wav", 2.4, "80k"),
    "jump": ("sfx_wow_launch_whoosh_01.wav", None, "64k"),
    "car_land": ("sfx_car_land_1.wav", None, "64k"),
    "crash": ("sfx_crash_impact_big_1.wav", 2.0, "80k"),
    "respawn": ("sfx_wow_launch_whoosh_02.wav", None, "64k"),
    "finish_1st": ("sfx_finish_win_1st.wav", 4.5, "80k"),
    "finish_2nd": ("sfx_finish_win_2nd.wav", 4.5, "80k"),
    "finish_3rd": ("sfx_finish_win_3rd.wav", 4.5, "80k"),
    "finish_lose": ("sfx_finish_lose.wav", 4.5, "80k"),
    "ui_click": ("sfx_menu_click.wav", None, "64k"),
    "ui_confirm": ("sfx_menu_confirm.wav", 0.9, "64k"),
    "ui_deny": ("sfx_menu_denied.wav", None, "64k"),
    "ui_pause": ("sfx_menu_pause.wav", None, "64k"),
    "ui_play": ("sfx_menu_play.wav", 1.2, "64k"),
}


def find_member(zf, suffix):
    for name in zf.namelist():
        if name.endswith(suffix):
            return name
    raise SystemExit(f"missing {suffix} in archive")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--obb", required=True)
    ap.add_argument("--apk", required=True)
    args = ap.parse_args()
    if shutil.which("ffmpeg") is None:
        raise SystemExit("ffmpeg not found")
    OUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as td:
        td = Path(td)
        with zipfile.ZipFile(args.obb) as zf:
            for cue, (wav, dur, br) in SFX.items():
                member = find_member(zf, "/" + wav)
                src = td / wav
                src.write_bytes(zf.read(member))
                dst = OUT / f"{cue}.mp3"
                cmd = ["ffmpeg", "-y", "-loglevel", "error", "-i", str(src)]
                if dur:
                    fade = min(0.25, dur * 0.25)
                    cmd += ["-t", str(dur), "-af", f"afade=t=out:st={dur - fade:.2f}:d={fade:.2f}"]
                cmd += ["-ac", "1", "-ar", "44100", "-c:a", "libmp3lame", "-b:a", br, str(dst)]
                subprocess.run(cmd, check=True)
        with zipfile.ZipFile(args.apk) as zf:
            member = find_member(zf, "_ost.mp3")
            (OUT / "music.mp3").write_bytes(zf.read(member))
    manifest = {
        "source": "Asphalt 8: Airborne (Gameloft) — user-provided APK/OBB",
        "music": "music.mp3",
        "cues": {cue: f"{cue}.mp3" for cue in SFX},
    }
    (OUT / "manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n")
    total = sum(p.stat().st_size for p in OUT.iterdir() if p.is_file())
    print(f"{len(SFX)} cues + music, {total / 1024:.0f} KiB")


if __name__ == "__main__":
    main()
