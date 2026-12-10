"""Generates the README sequence diagrams as SVG (AkaPaws palette).

Usage: python3 docs/images/generate.py docs/images
"""
import sys
from html import escape

NIGHT, NAVY, BLUE, SKY, ORANGE, INK, MIST = "#061629", "#0b2847", "#0099cc", "#6fd0f5", "#ff9933", "#eaf3fa", "#93aac0"
FONT = "ui-sans-serif, system-ui, -apple-system, 'Segoe UI', Helvetica, Arial, sans-serif"
W = 960

def diagram(title, lanes, rows, sections, height):
    xs = {name: 110 + i * 245 for i, name in enumerate(lanes)}
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{height}" viewBox="0 0 {W} {height}" role="img" aria-label="{escape(title)}">',
           f'<title>{escape(title)}</title>',
           '<defs>']
    for name, color in (("sky", SKY), ("mist", MIST), ("orange", ORANGE)):
        out.append(f'<marker id="a-{name}" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M0 0 L10 5 L0 10 z" fill="{color}"/></marker>')
    out.append('</defs>')
    out.append(f'<rect width="{W}" height="{height}" rx="16" fill="{NIGHT}"/>')
    out.append(f'<g font-family="{FONT}">')
    # section bands
    for label, y0, y1 in sections:
        out.append(f'<rect x="16" y="{y0}" width="{W-32}" height="{y1-y0}" rx="10" fill="{NAVY}" fill-opacity="0.45"/>')
        out.append(f'<text x="30" y="{y0+20}" font-size="12" fill="{MIST}">{escape(label)}</text>')
    # lifelines + boxes
    for name, x in xs.items():
        out.append(f'<line x1="{x}" y1="94" x2="{x}" y2="{height-24}" stroke="{MIST}" stroke-opacity="0.35" stroke-dasharray="2 5"/>')
        gateway = name == "Gateway"
        fill, stroke, color = (BLUE, BLUE, NIGHT) if gateway else (NAVY, BLUE, INK)
        out.append(f'<rect x="{x-80}" y="40" width="160" height="48" rx="12" fill="{fill}" stroke="{stroke}" stroke-opacity="{1 if gateway else 0.6}"/>')
        out.append(f'<text x="{x}" y="70" font-size="16" font-weight="700" text-anchor="middle" fill="{color}">{escape(name)}</text>')
    # arrows
    for n, row in enumerate(rows, 1):
        src, dst, y, label, kind = row[:5]
        x1, x2 = xs[src], xs[dst]
        d = 1 if x2 > x1 else -1
        color, marker, dash = {"call": (SKY, "sky", ""), "reply": (MIST, "mist", ' stroke-dasharray="6 5"'), "ad": (ORANGE, "orange", "")}[kind]
        out.append(f'<line x1="{x1 + d*4}" y1="{y}" x2="{x2 - d*6}" y2="{y}" stroke="{color}" stroke-width="2"{dash} marker-end="url(#a-{marker})"/>')
        mid = (x1 + x2) / 2
        num = row[5] if len(row) > 5 else n
        if num:
            cx = x1 + d * 18  # at the arrow's start, away from the arrowhead
            out.append(f'<circle cx="{cx}" cy="{y-13}" r="9" fill="{color}"/>')
            out.append(f'<text x="{cx}" y="{y-9}" font-size="11" font-weight="700" text-anchor="middle" fill="{NIGHT}">{num}</text>')
        out.append(f'<text x="{mid + 10}" y="{y-8}" font-size="13" text-anchor="middle" fill="{INK}">{escape(label)}</text>')
    out.append('</g></svg>')
    return "\n".join(out)

ssai = diagram(
    "Server-side ad insertion: how a manifest and its segments flow through the gateway",
    ["Browser", "Gateway", "Origin", "Ad service"],
    [
        ("Browser", "Gateway", 156, "GET /videos/x.m3u8 (X-Pet: cat)", "call"),
        ("Gateway", "Origin", 196, "GET manifest", "call"),
        ("Origin", "Gateway", 232, "original manifest", "reply"),
        ("Gateway", "Ad service", 272, "POST manifest, X-PET: cat", "ad"),
        ("Ad service", "Gateway", 308, "manifest with ads", "reply"),
        ("Gateway", "Browser", 344, "manifest with ads", "reply"),
        ("Browser", "Gateway", 426, "GET /videos/*.ts", "call", 7),
        ("Gateway", "Origin", 426, "proxy", "call", None),
        ("Browser", "Gateway", 470, "GET /ad/*.ts", "ad", 8),
        ("Gateway", "Ad service", 470, "proxy", "ad", None),
    ],
    [("Manifest", 110, 362), ("Segments", 380, 490)],
    514,
)
thumb = diagram(
    "Thumbnails: the gateway streams the origin image into the resizer",
    ["Browser", "Gateway", "Origin", "Image resizer"],
    [
        ("Browser", "Gateway", 156, "GET /thumbnails/x.jpg", "call"),
        ("Gateway", "Origin", 196, "GET image", "call"),
        ("Origin", "Gateway", 232, "image (streamed)", "reply"),
        ("Gateway", "Image resizer", 272, "POST image ?width=480&height=380", "call"),
        ("Image resizer", "Gateway", 308, "resized JPEG", "reply"),
        ("Gateway", "Browser", 344, "480×380 JPEG", "reply"),
    ],
    [("Thumbnail", 110, 362)],
    386,
)
outdir = sys.argv[1]
open(f"{outdir}/ssai-flow.svg", "w").write(ssai)
open(f"{outdir}/thumbnail-flow.svg", "w").write(thumb)
