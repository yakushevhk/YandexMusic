#!/usr/bin/env python3
"""Generate deterministic Wave textures and embedded-svg wrappers.

Most textures are monochrome alpha masks tinted at runtime. The canonical
fixed-brand flame is instead generated as independent multicolor dark/light
WebP sprites because runtime SVG tinting cannot preserve multiple colors.
Keeping the expensive Gaussian/organic work offline avoids first-frame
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



def canonical_flame_rgba(light: bool) -> np.ndarray:
    """Generate an independent fixed-orientation flame approximation.

    The silhouette and palette are procedural measurements/landmarks, not copied
    pixels or video frames from the proprietary fallback media.
    """
    yy, xx = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
    x = (xx + 0.5 - SIZE / 2) / (SIZE / 2)
    y = (yy + 0.5 - SIZE / 2) / (SIZE / 2)
    r = np.sqrt((x / 1.08) ** 2 + (y / 0.96) ** 2)
    th = np.arctan2(y, x)

    def delta(center: float) -> np.ndarray:
        return (th - center + np.pi) % (2 * np.pi) - np.pi

    noise = stable_noise(29, 10)

    boundary = 0.49
    boundary += 0.17 * np.exp(-(delta(-np.pi / 2) ** 2) / (2 * 0.27**2))
    boundary += 0.18 * np.exp(-(delta(np.pi) ** 2) / (2 * 0.35**2))
    boundary += 0.14 * np.exp(-(delta(0.0) ** 2) / (2 * 0.28**2))
    boundary += 0.12 * np.exp(-(delta(np.pi / 2) ** 2) / (2 * 0.28**2))
    boundary += (
        0.075 * np.exp(-(delta(1.25) ** 2) / (2 * 0.15**2))
        + 0.055 * np.exp(-(delta(1.78) ** 2) / (2 * 0.12**2))
        + 0.035 * np.exp(-(delta(2.25) ** 2) / (2 * 0.16**2))
    )
    boundary += (
        0.035 * np.sin(5 * th + 0.7)
        + 0.026 * np.cos(9 * th - 0.2)
        + 0.014 * np.sin(14 * th + 0.4)
    )
    boundary -= 0.045 * np.exp(-(delta(-2.35) ** 2) / (2 * 0.30**2))

    outer = np.clip((boundary - r) / 0.12, 0, 1)
    outer = gaussian_filter(outer, 4.5 * SIZE / 768)
    detail_noise = stable_noise(30, 4)
    outer = np.clip(outer * (0.48 + 0.52 * noise + 0.18 * detail_noise), 0, 1)
    outer = np.clip(outer * 1.18, 0, 1) ** 0.68

    halo = np.clip((boundary + 0.25 - r) / 0.34, 0, 1)
    halo = gaussian_filter(halo, 7.0 * SIZE / 768)
    halo = np.clip(halo * (0.48 + 0.42 * noise), 0, 1) ** 1.45

    # The hot mass is an irregular fixed shape: broad left/lower body, angled
    # upper edge, right-middle concave neck and smaller right hot lobe.
    # Measured landmark contour of the canonical hot mass, normalized to the
    # square media frame. It keeps the distinctive left mass, concave neck and
    # smaller right extension without copying raster pixels from the reference.
    poly = np.array([
        (0.003, -0.285), (0.104, -0.270), (0.185, -0.252), (0.207, -0.147),
        (0.181, -0.062), (0.127, -0.012), (0.216, 0.029), (0.320, 0.015),
        (0.398, -0.050), (0.481, -0.061), (0.469, -0.009), (0.469, 0.031),
        (0.433, 0.113), (0.360, 0.165), (0.264, 0.193), (0.167, 0.230),
        (0.091, 0.200), (0.001, 0.160), (-0.087, 0.203), (-0.167, 0.262),
        (-0.270, 0.289), (-0.376, 0.274), (-0.465, 0.213), (-0.510, 0.130),
        (-0.571, 0.080), (-0.588, 0.033), (-0.515, -0.029), (-0.453, -0.105),
        (-0.379, -0.177), (-0.300, -0.240), (-0.193, -0.252), (-0.089, -0.267),
    ])
    core_scale = 1.0
    core_cx = 0.0
    core_cy = 0.0
    pxx = (x - core_cx) / core_scale + core_cx
    pyy = (y - core_cy) / core_scale + core_cy
    inside = np.zeros_like(x, dtype=bool)
    for index, (x1, y1) in enumerate(poly):
        x2, y2 = poly[(index + 1) % len(poly)]
        crosses = (y1 > pyy) != (y2 > pyy)
        intersection_x = (x2 - x1) * (pyy - y1) / (y2 - y1) + x1
        inside ^= crosses & (pxx < intersection_x)
    mask = inside.astype(np.float32)
    mask = gaussian_filter(mask, 4.5 * SIZE / 768)
    edge_noise = stable_noise(31, 4)
    mask = np.clip(
        mask + (edge_noise - 0.5) * 0.16 * (1 - np.abs(mask - 0.5) * 2),
        0,
        1,
    )
    core = np.clip((mask - 0.08) / 0.76, 0, 1)
    interior_noise = stable_noise(32, 13)
    core = np.clip(core * (0.9 + 0.12 * interior_noise), 0, 1) ** 1.12

    def ellipse(cx: float, cy: float, rx: float, ry: float) -> np.ndarray:
        u = (x - cx) / rx
        v = (y - cy) / ry
        return np.exp(-(u * u + v * v) * 2.0)

    magfield = (
        0.9 * ellipse(0.34, -0.10, 0.42, 0.30)
        + 0.48 * ellipse(0.52, 0.04, 0.43, 0.20)
        + 0.5 * ellipse(0.18, -0.32, 0.32, 0.22)
        + 0.35 * ellipse(0.64, 0.12, 0.34, 0.14)
    )
    mag = np.clip((magfield - 0.55) / 0.30, 0, 1) * outer
    mag *= np.clip((x + 0.08) / 0.35, 0, 1) ** 0.9
    mag *= 1 - 0.55 * core
    mag *= 0.72 + 0.42 * noise
    mag = gaussian_filter(mag, 6.0 * SIZE / 768)
    mag = np.clip(mag * 0.9, 0, 1) ** 0.9

    redfield = ellipse(0.06, 0.35, 0.55, 0.38) + 0.5 * ellipse(-0.05, 0.48, 0.4, 0.3)
    red = np.clip((redfield - 0.42) / 0.34, 0, 1) * outer * (1 - core * 0.45)
    red = gaussian_filter(red, 2.2 * SIZE / 768)
    red = np.clip(red * 1.15, 0, 1) ** 0.8

    streak = np.zeros_like(x)
    for cy, amp, thickness, reach, phase in [
        (0.0, 0.58, 0.006, 1.0, 0.2),
        (0.12, 0.32, 0.007, 0.88, 1.7),
        (-0.13, 0.24, 0.005, 0.78, 2.8),
    ]:
        wave_y = cy + 0.018 * np.sin(3.2 * x + phase) + 0.006 * np.sin(9.0 * x - phase)
        line = amp * np.exp(-((y - wave_y) / thickness) ** 2)
        taper = np.clip((reach - np.abs(x)) / 0.24, 0, 1) ** 0.65
        streak += line * taper
    streak *= outer**0.45
    streak = np.clip(streak, 0, 1)

    if light:
        yellow = np.array([1.0, 0.9, 0.0], dtype=np.float32)
        hot = np.array([0.96, 0.08, 0.005], dtype=np.float32)
        orange = np.array([1.0, 0.42, 0.0], dtype=np.float32)
        redc = np.array([0.94, 0.015, 0.025], dtype=np.float32)
        magc = np.array([0.92, 0.015, 0.34], dtype=np.float32)
    else:
        yellow = np.array([1.0, 0.96, 0.03], dtype=np.float32)
        hot = np.array([1.0, 0.43, 0.015], dtype=np.float32)
        orange = np.array([0.94, 0.32, 0.015], dtype=np.float32)
        redc = np.array([0.90, 0.005, 0.015], dtype=np.float32)
        magc = np.array([0.88, 0.02, 0.39], dtype=np.float32)

    vert = np.clip((y + 0.15) / 0.65, 0, 1)[..., None]
    if light:
        base = yellow * (1 - vert) + orange * vert
        body = np.maximum(outer * 0.72, halo * 0.95)
    else:
        base = orange * (1 - vert) + redc * vert
        body = np.maximum(outer, halo * 0.82)
    rgb = base * body[..., None]
    red_weight = (red * (0.34 if light else 0.55))[..., None]
    rgb = rgb * (1 - red_weight) + redc * red_weight
    mag_weight = np.clip(mag * 0.62, 0, 1)[..., None]
    rgb = rgb * (1 - mag_weight) + magc * mag_weight

    core_weight = np.clip(core * 0.92, 0, 1)[..., None]
    hot_left = ellipse(-0.25, 0.07, 0.43, 0.29)
    hot_right = ellipse(0.37, 0.01, 0.17, 0.12)
    hot_lower_left = ellipse(-0.28, 0.20, 0.25, 0.16)
    brightness = np.clip(hot_left + 0.9 * hot_right + 0.45 * hot_lower_left, 0, 1)
    if light:
        brightness = np.clip(brightness * 0.68, 0, 1)
    core_tone = (1 - brightness) * (0.62 + 0.38 * interior_noise)
    edgecol = yellow * (1 - core_tone[..., None]) + hot * core_tone[..., None]
    rgb = rgb * (1 - core_weight) + edgecol * core_weight

    streak_weight = np.clip(streak * 0.52, 0, 1)[..., None]
    rgb = rgb * (1 - streak_weight) + np.array([1.0, 0.92, 0.1], dtype=np.float32) * streak_weight

    alpha = np.clip(halo * (0.42 if light else 0.48) + outer * (0.46 if light else 0.62) + core * 0.46 + mag * (0.12 if light else 0.18), 0, 1)
    edge = 1 - np.maximum(np.abs(x), np.abs(y))
    alpha *= np.clip(edge / 0.07, 0, 1) ** 0.9
    rgba = np.dstack([np.clip(rgb, 0, 1), np.clip(alpha, 0, 1)])
    return (rgba * 255).astype(np.uint8)


def write_rgb_texture(name: str, rgba: np.ndarray) -> None:
    webp_path = OUT / f"{name}.webp"
    Image.fromarray(rgba, "RGBA").save(webp_path, "WEBP", lossless=True, quality=100, method=6)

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
    write_rgb_texture("flame-dark", canonical_flame_rgba(False))
    write_rgb_texture("flame-light", canonical_flame_rgba(True))


if __name__ == "__main__":
    main()
