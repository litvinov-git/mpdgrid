#!/usr/bin/env python3
"""Makes a synthetic music library for the benchmarks: `N` albums of one one-second silent FLAC file each, with a
600x600 `cover.jpg` of its own colour. Usage: library.py DIR N"""
import subprocess, sys, colorsys
from pathlib import Path
from PIL import Image

root, n = Path(sys.argv[1]), int(sys.argv[2])
silent = root / ".silent.flac"
root.mkdir(parents=True, exist_ok=True)
subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", "anullsrc=r=22050:cl=mono", "-t", "1", str(silent)], check=True)
for i in range(n):
    d = root / f"Artist {i % 40:02d}" / f"Album {i:05d}"
    d.mkdir(parents=True, exist_ok=True)
    track = d / "01 Song.flac"
    # Tags make MPD list the album, artist and year.
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", str(silent), "-c", "copy",
                    "-metadata", f"title=Song {i}", "-metadata", f"artist=Artist {i % 40:02d}",
                    "-metadata", f"album=Album {i:05d}", "-metadata", f"date={1970 + i % 50}", str(track)], check=True)
    r, g, b = colorsys.hsv_to_rgb((i * 0.618) % 1.0, 0.8, 0.9)
    Image.new("RGB", (600, 600), (int(r * 255), int(g * 255), int(b * 255))).save(d / "cover.jpg", quality=85)
silent.unlink()
