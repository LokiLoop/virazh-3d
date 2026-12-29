#!/usr/bin/env python3
"""Download CC0 PBR texture masters (2K) for virazh3d from Poly Haven and ambientCG."""
import io
import json
import os
import sys
import time
import urllib.request
import zipfile
from datetime import date
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
TEX = ROOT / "textures"
RAW = ROOT / "_raw"
UA = "virazh3d-asset-research/1.0 (asset sourcing; 2026-12-29)"

POLYHAVEN = [
    ("asphalt_track", "asphalt_track", "asphalt"),
    ("asphalt_pit_lane", "asphalt_pit_lane", "asphalt"),
    ("brick_wall_006", "brick_wall_006", "brick"),
    ("concrete_wall_008", "concrete_wall_008", "concrete"),
    ("gravel", "gravel", "ground"),
    ("grass_ground", "grass_ground", "grass"),
    ("rock_face", "rock_face", "rock"),
    ("corrugated_iron_02", "corrugated_iron_02", "metal"),
    ("roof_slates_02", "roof_slates_02", "roof"),
]
PH_MAPS = [("Diffuse", "diff"), ("nor_gl", "nor_gl"), ("arm", "arm"), ("Rough", "rough")]
ACG = [
    ("Grass005", "grass_lush", "grass"),
]


def fetch(url, timeout=180):
    last = None
    for attempt in range(4):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": UA})
            with urllib.request.urlopen(req, timeout=timeout) as r:
                return r.read()
        except Exception as e:  # noqa: BLE001
            last = e
            time.sleep(2 + attempt * 3)
    raise RuntimeError(f"failed {url}: {last}")


def save_image(data, path):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    with Image.open(path) as im:
        im.load()
        return im.size, im.mode, len(data)


def main():
    RAW.mkdir(parents=True, exist_ok=True)
    idx = json.loads(fetch("https://api.polyhaven.com/assets?t=textures"))
    manifest = {"generated": str(date.today()), "sources": []}

    for slug, asset, category in POLYHAVEN:
        meta = idx[asset]
        files = json.loads(fetch(f"https://api.polyhaven.com/files/{asset}"))
        (RAW / f"polyhaven_{asset}_files.json").write_text(json.dumps(files, indent=2))
        outdir = TEX / slug
        outdir.mkdir(parents=True, exist_ok=True)
        maps = []
        for ph_key, suffix in PH_MAPS:
            node = files[ph_key]["2k"]["jpg"]
            url = node["url"]
            fname = f"{asset}_{suffix}_2k.jpg"
            data = fetch(url)
            size, mode, nbytes = save_image(data, outdir / fname)
            maps.append({"map": suffix, "file": fname, "size": list(size), "mode": mode,
                         "bytes": nbytes, "url": url, "source_bytes": node.get("size")})
            print(f"PH {slug}/{fname} {size} {nbytes//1024} KiB", flush=True)
        manifest["sources"].append({
            "slug": slug, "title": meta.get("name", asset), "category": category,
            "source": "Poly Haven", "asset_id": asset,
            "page_url": f"https://polyhaven.com/a/{asset}",
            "api_url": f"https://api.polyhaven.com/files/{asset}",
            "authors": list(meta.get("authors", {}).keys()),
            "license": "CC0 1.0 Universal (Public Domain Dedication)",
            "license_url": "https://creativecommons.org/publicdomain/zero/1.0/",
            "ai": "no (photogrammetry / authored material per Poly Haven; metadata has no AI flag)",
            "dimensions_mm": meta.get("dimensions"),
            "resolution": "2K (2048x2048)",
            "maps": maps,
        })

    # ambientCG: one lush green grass (procedural PBR), zip contains 2K JPG map set + license.
    for asset, slug, category in ACG:
        meta_json = json.loads(fetch(f"https://ambientcg.com/api/v2/full_json?id={asset}&include=downloadData,imageData,displayData"))
        (RAW / f"ambientcg_{asset}.json").write_text(json.dumps(meta_json, indent=2))
        m0 = meta_json["foundAssets"][0]
        dl = next(d for d in m0["downloadFolders"]["default"]["downloadFiletypeCategories"]["zip"]["downloads"]
                  if d["attribute"] == "2K-JPG")
        url = dl["downloadLink"]
        zpath = RAW / f"{asset}_2K-JPG.zip"
        zdata = fetch(url, timeout=300)
        zpath.write_bytes(zdata)
        print(f"ACG {asset} zip {len(zdata)} bytes", flush=True)
        outdir = TEX / slug
        outdir.mkdir(parents=True, exist_ok=True)
        wanted = {"Color": "diff", "NormalGL": "nor_gl", "Roughness": "rough", "AmbientOcclusion": "ao"}
        maps = []
        with zipfile.ZipFile(io.BytesIO(zdata)) as z:
            names = z.namelist()
            for suffix_src, suffix in wanted.items():
                cand = [n for n in names if n.endswith(f"_{suffix_src}.jpg")]
                if not cand:
                    print("  missing", suffix_src, "in", [n for n in names if n.endswith('.jpg')][:15])
                    continue
                data = z.read(cand[0])
                fname = f"{asset}_{suffix}_2k.jpg"
                size, mode, nbytes = save_image(data, outdir / fname)
                maps.append({"map": suffix, "file": fname, "size": list(size), "mode": mode,
                             "bytes": nbytes, "url": url, "zip_member": cand[0]})
                print(f"ACG {slug}/{fname} {size} {nbytes//1024} KiB", flush=True)
            for lic in [n for n in names if "license" in n.lower() or n.lower().endswith(".txt")]:
                (outdir / Path(lic).name).write_bytes(z.read(lic))
        manifest["sources"].append({
            "slug": slug, "title": m0.get("displayName", asset), "category": category,
            "source": "ambientCG", "asset_id": asset,
            "page_url": f"https://ambientcg.com/view?id={asset}",
            "api_url": f"https://ambientcg.com/api/v2/full_json?id={asset}",
            "authors": ["ambientCG (Lennart Demes)"],
            "license": "CC0 1.0 Universal (Public Domain Dedication)",
            "license_url": "https://creativecommons.org/publicdomain/zero/1.0/",
            "ai": "no (asset metadata creationMethod: %s)" % m0.get("creationMethod"),
            "resolution": "2K (2048x2048)",
            "zip_url": url,
            "maps": maps,
        })

    (TEX / "manifest.json").write_text(json.dumps(manifest, indent=2, ensure_ascii=False))
    print("done", len(manifest["sources"]), "materials")


if __name__ == "__main__":
    main()
