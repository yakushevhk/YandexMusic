#!/usr/bin/env python3
"""Generate deterministic alpha-vapor textures and embedded-svg wrappers for My Wave.

The app tints these monochrome alpha masks at runtime. Keeping the expensive
Gaussian/organic work in these offline textures avoids first-frame SVG filter
rasterization freezes in the desktop app.
"""

from pathlib import Path
import base64

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "assets" / "wave"
SIZE = 512


def fourier_noise(theta: np.ndarray, rng: np.random.Generator, harmonics: int, power: float) -> np.ndarray:
    out = np.zeros_like(theta)
    for n in range(1, harmonics + 1):
        amp = rng.uniform(0.4, 1.0) / (n**power)
        out += amp * np.cos(n * theta + rng.uniform(0, 2 * np.pi))
    out -= out.min()
    out /= max(out.max(), 1e-6)
    return out


def vapor_alpha(seed: int, kind: str) -> np.ndarray:
    rng = np.random.default_rng(seed)
    yy, xx = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
    x = (xx + 0.5 - SIZE / 2) / (SIZE / 2)
    y = (yy + 0.5 - SIZE / 2) / (SIZE / 2)
    r = np.sqrt(x * x + y * y)
    theta = np.arctan2(y, x)

    if kind == "base":
        base_radius, base_width = 0.59, 0.15
        turb_amp, blob_count, blob_amp = 0.34, 15, 0.62
    elif kind == "wisps":
        base_radius, base_width = 0.565, 0.095
        turb_amp, blob_count, blob_amp = 0.46, 21, 0.78
    else:  # haze
        base_radius, base_width = 0.66, 0.22
        turb_amp, blob_count, blob_amp = 0.28, 13, 0.54

    large = fourier_noise(theta, rng, 12, 1.35)
    detail = fourier_noise(theta, rng, 8, 1.1)
    radius = base_radius + (large - 0.5) * (0.11 if kind != "haze" else 0.085)
    width = base_width * (0.78 + 0.46 * detail)
    ring = np.exp(-((r - radius) / np.maximum(width, 0.045)) ** 2)

    turbulence = gaussian_filter(
        rng.normal(0, 1, (SIZE, SIZE)).astype(np.float32),
        sigma=8 if kind != "wisps" else 5,
    )
    turbulence = (turbulence - turbulence.min()) / max(turbulence.max() - turbulence.min(), 1e-6)
    ring *= 0.16 + turb_amp * turbulence + 0.62 * (detail**1.8)

    blobs = np.zeros_like(ring)
    for _ in range(blob_count):
        angle = rng.uniform(-np.pi, np.pi)
        blob_radius = base_radius + rng.normal(0, 0.11 if kind != "haze" else 0.15)
        cx = blob_radius * np.cos(angle)
        cy = blob_radius * np.sin(angle)
        radial_sigma = rng.uniform(0.075, 0.15 if kind != "wisps" else 0.12)
        tangent_sigma = radial_sigma * rng.uniform(1.25, 2.2)
        rotation = angle + np.pi / 2 + rng.normal(0, 0.32)
        dx = x - cx
        dy = y - cy
        ca = np.cos(rotation)
        sa = np.sin(rotation)
        u = (dx * ca + dy * sa) / radial_sigma
        v = (-dx * sa + dy * ca) / tangent_sigma
        blobs += rng.uniform(0.32, blob_amp) * np.exp(-(u * u + v * v) * 1.65)

    alpha = ring * (0.56 if kind != "wisps" else 0.5) + blobs * (0.68 if kind == "wisps" else 0.58)

    # Deep soft central hole and a boundaryless outer falloff.
    alpha *= np.clip((r - 0.25) / 0.25, 0, 1) ** 0.78
    edge_distance = 1 - np.maximum(np.abs(x), np.abs(y))
    alpha = gaussian_filter(alpha, sigma=2.0 if kind != "wisps" else 1.8)
    alpha *= np.clip(edge_distance / 0.085, 0, 1) ** 0.85
    alpha /= max(np.percentile(alpha, 99.35), 1e-6)
    alpha = np.clip(alpha, 0, 1) ** (0.78 if kind == "wisps" else 0.9)
    alpha[:2, :] = 0
    alpha[-2:, :] = 0
    alpha[:, :2] = 0
    alpha[:, -2:] = 0
    return (alpha * 235).astype(np.uint8)


def flame_core_alpha(seed: int) -> np.ndarray:
    """Independently generated horizontal flame silhouette inspired by measured canonical motion.

    This is procedural geometry/noise, not a copy of the proprietary fallback video.
    """
    rng = np.random.default_rng(seed)
    yy, xx = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
    x = (xx + 0.5 - SIZE / 2) / (SIZE / 2)
    y = (yy + 0.5 - SIZE / 2) / (SIZE / 2)
    xe = x / 1.22
    ye = y / 0.86
    r = np.sqrt(xe * xe + ye * ye)
    theta = np.arctan2(ye, xe)
    boundary = (
        0.48
        + 0.075 * np.cos(2 * theta + 0.35)
        - 0.055 * np.cos(3 * theta - 1.1)
        + 0.045 * np.sin(5 * theta + 0.8)
        + 0.025 * np.cos(8 * theta - 2.2)
    )
    boundary += 0.055 * np.exp(-((theta - 0.05) / 0.55) ** 2)
    boundary += 0.04 * np.exp(-((theta + 1.45) / 0.5) ** 2)
    alpha = np.clip((boundary - r) / 0.055, 0, 1)
    alpha *= 1 - 0.28 * np.exp(-((x + 0.32) / 0.16) ** 2 - ((y + 0.22) / 0.12) ** 2)
    alpha *= 1 - 0.20 * np.exp(-((x - 0.30) / 0.16) ** 2 - ((y - 0.24) / 0.13) ** 2)
    for cy, amp, rx in [(0.0, 0.13, 0.95), (-0.08, 0.065, 0.72), (0.16, 0.05, 0.76)]:
        alpha += amp * np.exp(-((y - cy) / 0.012) ** 2) * np.exp(-((x / rx) ** 2))
    turbulence = gaussian_filter(rng.normal(0, 1, (SIZE, SIZE)).astype(np.float32), sigma=9)
    turbulence = (turbulence - turbulence.min()) / max(turbulence.max() - turbulence.min(), 1e-6)
    alpha *= 0.92 + 0.14 * turbulence
    alpha = gaussian_filter(alpha, sigma=2.4)
    edge_distance = 1 - np.maximum(np.abs(x), np.abs(y))
    alpha *= np.clip(edge_distance / 0.08, 0, 1) ** 0.9
    alpha = np.clip(alpha, 0, 1) ** 0.78
    return (alpha * 235).astype(np.uint8)


def angular_delta(theta: np.ndarray, center: float) -> np.ndarray:
    return (theta - center + np.pi) % (2 * np.pi) - np.pi


def flame_coordinate_field() -> tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
    yy, xx = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
    x = (xx + 0.5 - SIZE / 2) / (SIZE / 2)
    y = (yy + 0.5 - SIZE / 2) / (SIZE / 2)
    # The measured fallback silhouette is only slightly wider than it is tall.
    # Earlier radial vapor masks were almost circular and the first core mask was
    # too squat; this elliptic space keeps the finished flame near a 1.15:1 ratio.
    xe = x / 1.18
    ye = y / 0.9
    r = np.sqrt(xe * xe + ye * ye)
    theta = np.arctan2(ye, xe)
    return x, y, r, theta, xe


def canonical_flame_boundary(theta: np.ndarray) -> np.ndarray:
    boundary = (
        0.57
        + 0.026 * np.sin(3 * theta + 0.45)
        + 0.022 * np.cos(5 * theta - 0.9)
        + 0.016 * np.sin(8 * theta + 1.7)
        + 0.01 * np.cos(11 * theta - 0.35)
    )
    # Fixed asymmetric landmarks visible in the canonical fallback: a high upper
    # tongue, several lower tongues, a left hot mass, and a concave bite on the
    # right-middle edge.
    boundary += 0.145 * np.exp(-((angular_delta(theta, -np.pi / 2)) / 0.38) ** 2)
    boundary += 0.105 * np.exp(-((angular_delta(theta, np.pi / 2)) / 0.5) ** 2)
    boundary += 0.055 * np.exp(-((angular_delta(theta, 1.18)) / 0.24) ** 2)
    boundary += 0.07 * np.exp(-((angular_delta(theta, np.pi)) / 0.58) ** 2)
    boundary += 0.05 * np.exp(-((angular_delta(theta, -0.72)) / 0.42) ** 2)
    boundary -= 0.165 * np.exp(-((angular_delta(theta, 0.02)) / 0.25) ** 2)
    return boundary


def stable_noise(seed: int, sigma: float) -> np.ndarray:
    rng = np.random.default_rng(seed)
    noise = gaussian_filter(rng.normal(0, 1, (SIZE, SIZE)).astype(np.float32), sigma=sigma)
    return (noise - noise.min()) / max(noise.max() - noise.min(), 1e-6)


def edge_fade(alpha: np.ndarray, width: float = 0.07) -> np.ndarray:
    yy, xx = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
    x = (xx + 0.5 - SIZE / 2) / (SIZE / 2)
    y = (yy + 0.5 - SIZE / 2) / (SIZE / 2)
    edge_distance = 1 - np.maximum(np.abs(x), np.abs(y))
    return alpha * np.clip(edge_distance / width, 0, 1) ** 0.9


def canonical_flame_alpha(seed: int, kind: str) -> np.ndarray:
    x, y, r, theta, _ = flame_coordinate_field()
    boundary = canonical_flame_boundary(theta)
    noise = stable_noise(seed, 7 if kind != "haze" else 11)

    if kind == "core":
        core_boundary = boundary - 0.025
        core_boundary -= 0.095 * np.exp(-((angular_delta(theta, 0.0)) / 0.31) ** 2)
        core_boundary += 0.035 * np.exp(-((angular_delta(theta, np.pi)) / 0.62) ** 2)
        alpha = np.clip((core_boundary - r) / 0.058, 0, 1)
        # The hot yellow mass in the reference is not a uniform filled silhouette:
        # it burns most strongly left/lower-centre and lets the orange body show
        # through toward the right edge.
        directional_core = np.clip((0.7 - x + y * 0.22) / 1.35, 0, 1)
        alpha *= 0.25 + 0.75 * directional_core
        alpha *= 0.91 + 0.13 * noise
        alpha = gaussian_filter(alpha, sigma=2.5)
        alpha = np.clip(alpha, 0, 1) ** 0.88
    elif kind == "base":
        alpha = np.clip((boundary + 0.035 - r) / 0.085, 0, 1)
        alpha *= 0.78 + 0.28 * noise
        alpha = gaussian_filter(alpha, sigma=3.0)
        alpha = np.clip(alpha, 0, 1) ** 0.72
    elif kind == "haze":
        alpha = np.clip((boundary + 0.15 - r) / 0.16, 0, 1)
        alpha *= 0.55 + 0.42 * noise
        alpha = gaussian_filter(alpha, sigma=7.0)
        alpha = np.clip(alpha, 0, 1) ** 0.68
    elif kind == "wisps-a":
        outer = np.clip((boundary + 0.11 - r) / 0.1, 0, 1)
        inner_empty = 0.42 + 0.58 * np.clip((r - boundary + 0.04) / 0.18, 0, 1)
        directional = np.clip(((x * 0.86 - y * 0.72) + 0.42) / 0.72, 0, 1) ** 1.25
        alpha = outer * inner_empty * directional
        alpha *= 0.68 + 0.42 * noise
        alpha = gaussian_filter(alpha, sigma=2.3)
        alpha = np.clip(alpha * 1.75, 0, 1) ** 0.66
    else:  # wisps-b: the canonical thin horizontal light streaks plus a small hot edge.
        streaks = np.zeros_like(x)
        for cy, amp, thickness, reach in [
            (-0.015, 0.92, 0.008, 0.98),
            (0.115, 0.58, 0.009, 0.88),
            (-0.135, 0.42, 0.007, 0.78),
        ]:
            line = amp * np.exp(-((y - cy) / thickness) ** 2)
            taper = np.clip((reach - np.abs(x)) / 0.24, 0, 1) ** 0.55
            streaks += line * taper
        edge = np.clip((boundary + 0.025 - r) / 0.065, 0, 1) * np.clip((r - boundary + 0.1) / 0.18, 0, 1)
        edge *= np.clip((x + 0.18) / 0.52, 0, 1) ** 1.4
        alpha = np.clip(streaks + edge * 0.5, 0, 1)
        alpha *= 0.86 + 0.2 * noise
        alpha = gaussian_filter(alpha, sigma=1.1)
        alpha = np.clip(alpha, 0, 1) ** 0.86

    alpha = edge_fade(alpha)
    alpha[:2, :] = 0
    alpha[-2:, :] = 0
    alpha[:, :2] = 0
    alpha[:, -2:] = 0
    return (np.clip(alpha, 0, 1) * 235).astype(np.uint8)


def write_alpha_texture(name: str, alpha: np.ndarray) -> None:
    rgba = np.dstack([
        np.full_like(alpha, 255),
        np.full_like(alpha, 255),
        np.full_like(alpha, 255),
        alpha,
    ])
    webp_path = OUT / f"{name}.webp"
    Image.fromarray(rgba, "RGBA").save(webp_path, "WEBP", lossless=True, quality=100, method=6)
    encoded = base64.b64encode(webp_path.read_bytes()).decode("ascii")
    svg = (
        '<svg xmlns="http://www.w3.org/2000/svg" '
        'xmlns:xlink="http://www.w3.org/1999/xlink" '
        f'width="{SIZE}" height="{SIZE}" viewBox="0 0 {SIZE} {SIZE}">'
        f'<image x="0" y="0" width="{SIZE}" height="{SIZE}" '
        f'xlink:href="data:image/webp;base64,{encoded}"/>'
        "</svg>\n"
    )
    (OUT / f"{name}.svg").write_text(svg)


def write_texture(name: str, seed: int, kind: str) -> None:
    alpha = vapor_alpha(seed, kind)
    rgba = np.dstack([
        np.full_like(alpha, 255),
        np.full_like(alpha, 255),
        np.full_like(alpha, 255),
        alpha,
    ])
    webp_path = OUT / f"{name}.webp"
    Image.fromarray(rgba, "RGBA").save(webp_path, "WEBP", lossless=True, quality=100, method=6)
    encoded = base64.b64encode(webp_path.read_bytes()).decode("ascii")
    svg = (
        '<svg xmlns="http://www.w3.org/2000/svg" '
        'xmlns:xlink="http://www.w3.org/1999/xlink" '
        f'width="{SIZE}" height="{SIZE}" viewBox="0 0 {SIZE} {SIZE}">'
        f'<image x="0" y="0" width="{SIZE}" height="{SIZE}" '
        f'xlink:href="data:image/webp;base64,{encoded}"/>'
        "</svg>\n"
    )
    (OUT / f"{name}.svg").write_text(svg)


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    for name, seed, kind in [
        ("vapor-base", 110, "base"),
        ("vapor-wisps-a", 220, "wisps-a"),
        ("vapor-wisps-b", 330, "wisps-b"),
        ("vapor-haze", 440, "haze"),
        ("vapor-core", 981, "core"),
    ]:
        write_alpha_texture(name, canonical_flame_alpha(seed, kind))


if __name__ == "__main__":
    main()
