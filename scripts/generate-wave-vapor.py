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
from scipy.ndimage import gaussian_filter, zoom

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "assets" / "wave"
SIZE = 512

# The offline flame rasterizer is deterministic: angular LUT time positions and
# simplex grid coordinates are fixed rather than wall-clock random. The baked
# window/envelope below was selected by comparing color, centroid, spread,
# contour overlap, boundary containment and horizontal spark direction against
# the official four-second fallback media; worker time itself starts at a
# random hour, so these are representative measured values, not extra canonical
# shader constants. Time 50 avoids the broad saturated angular-noise plateaus
# that otherwise clip into rectangular artifacts at sprite boundaries.
FLAME_TIME_START = 50.0
FLAME_TIME_STEP = 0.5
FLAME_HORIZONTAL_FIT = 1.25
BAKED_AUDIO = (0.05, 0.06, 0.02)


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



def flame_smoothstep(edge0: float, edge1: float, value: np.ndarray) -> np.ndarray:
    t = np.clip((value - edge0) / (edge1 - edge0), 0, 1)
    return t * t * (3 - 2 * t)


def tri_wave(value: np.ndarray) -> np.ndarray:
    return np.abs(np.mod(value, 1.0) - 0.5)


def angular_tri_noise(
    values: np.ndarray,
    time: float,
    z_values: np.ndarray | None = None,
) -> np.ndarray:
    """Evaluate the five-octave triangular angular noise used for flame sparks."""
    if z_values is None:
        z_values = np.zeros_like(values)
    points = np.stack(
        [values, np.zeros_like(values), z_values],
        axis=1,
    ).astype(np.float64)
    base = points.copy()
    falloff = 0.4
    result = np.full(len(values), 0.1)
    time_shift = time * 0.01
    for _ in range(5):
        triangle_x = tri_wave(base[:, 0] * 0.01)
        displacement = np.stack(
            [
                tri_wave(base[:, 2] * 0.01 + tri_wave(base[:, 1] * 0.2)),
                tri_wave(base[:, 2] * 0.01 + triangle_x),
                tri_wave(base[:, 1] * 0.01 + triangle_x),
            ],
            axis=1,
        )
        points += displacement + time_shift
        base *= 4.0
        falloff *= 0.9
        points *= 1.6
        result += tri_wave(
            points[:, 2]
            + tri_wave(0.6 * points[:, 0] + 0.1 * tri_wave(points[:, 1]))
        ) / falloff
    value = result + np.sin(result + np.sin(falloff) * 2.8) * 2.2
    return flame_smoothstep(0.0, 8.0, value)


def shape_spark(raw: np.ndarray) -> np.ndarray:
    spark2 = raw * raw
    spark4 = spark2 * spark2
    spark8 = spark4 * spark4
    spark = raw * 0.2 + spark8 * spark2
    gate_input = np.clip(0.3 / np.maximum(spark, 1e-5), 0, 1)
    gate = gate_input * gate_input * (3 - 2 * gate_input)
    return spark * gate


def hsl_unit(hue: float) -> np.ndarray:
    def channel(offset: float) -> float:
        n = (offset + hue / 30) % 12
        return 0.5 - 0.5 * max(-1, min(n - 3, 9 - n, 1))

    return np.array([channel(0), channel(8), channel(4)], dtype=np.float32)


def simplex_noise3(points: np.ndarray) -> np.ndarray:
    """Vectorized standard 3D simplex noise used by the canonical flame model."""
    v = np.asarray(points, dtype=np.float64).reshape(-1, 3)
    count = len(v)
    c1 = 1.0 / 6.0
    c2 = 1.0 / 3.0
    cells = np.floor(v + v.sum(axis=1, keepdims=True) * c2)
    x0 = v - cells + cells.sum(axis=1, keepdims=True) * c1

    edge = x0[:, [1, 2, 0]]
    greater = (x0 >= edge).astype(np.float64)
    lower = 1.0 - greater
    lower_zxy = lower[:, [2, 0, 1]]
    i1 = np.minimum(greater, lower_zxy)
    i2 = np.maximum(greater, lower_zxy)
    x1 = x0 - i1 + c1
    x2 = x0 - i2 + 2 * c1
    x3 = x0 - 1.0 + 3 * c1

    cells = np.mod(cells, 289.0)
    zero = np.zeros((count, 1))
    one = np.ones((count, 1))

    def permute(value: np.ndarray) -> np.ndarray:
        return np.mod(((value * 34.0) + 1.0) * value, 289.0)

    corners0 = np.concatenate([zero, i1[:, 0:1], i2[:, 0:1], one], axis=1)
    corners1 = np.concatenate([zero, i1[:, 1:2], i2[:, 1:2], one], axis=1)
    corners2 = np.concatenate([zero, i1[:, 2:3], i2[:, 2:3], one], axis=1)
    permutations = permute(
        permute(
            permute(cells[:, 2:3] + corners2) + cells[:, 1:2] + corners1
        )
        + cells[:, 0:1]
        + corners0
    )

    inv7 = 1.0 / 7.0
    ns = np.array([2 * inv7, 0.5 * inv7 - 1.0, inv7])
    j = permutations - 49.0 * np.floor(permutations * ns[2] * ns[2])
    x_floor = np.floor(j * ns[2])
    y_floor = np.floor(j - 7.0 * x_floor)
    gradient_x = x_floor * ns[0] + ns[1]
    gradient_y = y_floor * ns[0] + ns[1]
    height = 1.0 - np.abs(gradient_x) - np.abs(gradient_y)

    b0 = np.concatenate([gradient_x[:, 0:2], gradient_y[:, 0:2]], axis=1)
    b1 = np.concatenate([gradient_x[:, 2:4], gradient_y[:, 2:4]], axis=1)
    signs0 = np.floor(b0) * 2.0 + 1.0
    signs1 = np.floor(b1) * 2.0 + 1.0
    outside = -(height <= 0.0).astype(np.float64)

    def xzyw(value: np.ndarray) -> np.ndarray:
        return value[:, [0, 2, 1, 3]]

    shell_xxyy = np.concatenate(
        [outside[:, 0:1], outside[:, 0:1], outside[:, 1:2], outside[:, 1:2]],
        axis=1,
    )
    shell_zzww = np.concatenate(
        [outside[:, 2:3], outside[:, 2:3], outside[:, 3:4], outside[:, 3:4]],
        axis=1,
    )
    a0 = xzyw(b0) + xzyw(signs0) * shell_xxyy
    a1 = xzyw(b1) + xzyw(signs1) * shell_zzww

    p0 = np.stack([a0[:, 0], a0[:, 1], height[:, 0]], axis=1)
    p1 = np.stack([a0[:, 2], a0[:, 3], height[:, 1]], axis=1)
    p2 = np.stack([a1[:, 0], a1[:, 1], height[:, 2]], axis=1)
    p3 = np.stack([a1[:, 2], a1[:, 3], height[:, 3]], axis=1)

    def inverse_sqrt_approximation(value: np.ndarray) -> np.ndarray:
        return 1.79284291400159 - 0.85373472095314 * value

    p0 *= inverse_sqrt_approximation((p0 * p0).sum(axis=1, keepdims=True))
    p1 *= inverse_sqrt_approximation((p1 * p1).sum(axis=1, keepdims=True))
    p2 *= inverse_sqrt_approximation((p2 * p2).sum(axis=1, keepdims=True))
    p3 *= inverse_sqrt_approximation((p3 * p3).sum(axis=1, keepdims=True))

    result = np.zeros(count)
    for point, gradient in zip((x0, x1, x2, x3), (p0, p1, p2, p3)):
        weight = np.maximum(0.6 - (point * point).sum(axis=1), 0.0)
        weight *= weight
        result += 42.0 * weight * weight * (gradient * point).sum(axis=1)
    return result


def simplex_grid_exact(x_coords: np.ndarray, y_coords: np.ndarray, z: float) -> np.ndarray:
    grid_x, grid_y = np.meshgrid(x_coords, y_coords)
    points = np.stack(
        [grid_x.ravel(), grid_y.ravel(), np.full(grid_x.size, z)],
        axis=1,
    )
    return simplex_noise3(points).reshape(len(y_coords), len(x_coords)).astype(np.float32)


def simplex_grid(x_coords: np.ndarray, y_coords: np.ndarray, z: float) -> np.ndarray:
    # The canonical renderer caches noise at half resolution and relies on
    # bilinear filtering. Doing the same here is both closer and much cheaper.
    small_x = np.linspace(x_coords[0], x_coords[-1], SIZE // 2)
    small_y = np.linspace(y_coords[0], y_coords[-1], SIZE // 2)
    field = simplex_grid_exact(small_x, small_y, z)
    return zoom(field, 2.0, order=1, mode="nearest", prefilter=False).astype(np.float32)


def canonical_flame_rgba(light: bool, variant: int = 0) -> np.ndarray:
    """Rasterize an independent implementation of the canonical flame model.

    Reverse measurements established the structure: three noise-displaced radial
    layers, an angular triangular-noise spark LUT, layer radii/widths
    .95/.8/.65 and .8/.6/.4, spark strengths 1/.7/.4, offsets 0/1.57/3.14 and
    rotations (-.3,.3,.2), (-.3,-.3,-.2), (-.3,-.3,.2). This routine is a
    clean Python rasterizer using those measurements; it does not embed or copy
    proprietary shader source, raster pixels or video frames.
    """
    time = FLAME_TIME_START + variant * FLAME_TIME_STEP
    scale = 0.35
    horizontal_fit = FLAME_HORIZONTAL_FIT
    yy, xx = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
    tx = (xx + 0.5) / SIZE
    ty = (yy + 0.5) / SIZE
    uv_x = (tx * 2 - 1) / (scale * horizontal_fit)
    uv_y = (ty * 2 - 1) / scale
    base_len = np.sqrt(uv_x * uv_x + uv_y * uv_y)
    angle_index = np.arctan2(uv_y, uv_x) / 6.283

    # The original uses a 512-entry angular LUT. Evaluate it once and use
    # periodic bilinear interpolation instead of costly per-pixel octaves.
    lut_positions = np.arange(512, dtype=np.float64) / 512.0 - 0.5
    raw_spark = angular_tri_noise(lut_positions, time)
    # The canonical angular LUT hides the atan seam by blending toward a
    # shifted angular evaluation only in the narrow seam-weighted arc.
    angle = lut_positions * (2 * np.pi)
    shifted_angle = angle + np.pi
    shifted_angle = np.where(shifted_angle > np.pi, shifted_angle - 2 * np.pi, shifted_angle)
    shifted_index = shifted_angle / (2 * np.pi)
    seam_angle = (shifted_angle + np.pi) * 0.5
    seam_weight = flame_smoothstep(
        np.full_like(lut_positions, 0.9),
        np.ones_like(lut_positions),
        np.sin(seam_angle),
    )
    seam_spark = angular_tri_noise(shifted_index, time, shifted_index)
    raw_spark = raw_spark * (1 - seam_weight) + seam_spark * seam_weight
    lut = shape_spark(raw_spark)
    lut_coord = ((angle_index + 0.5) % 1.0) * 512.0
    lut_floor = np.floor(lut_coord)
    lut_i0 = lut_floor.astype(np.int32) % 512
    lut_frac = (lut_coord - lut_floor).astype(np.float32)
    spark = lut[lut_i0] * (1 - lut_frac) + lut[(lut_i0 + 1) % 512] * lut_frac

    x_noise = uv_x[0] * 1.2
    y_noise = uv_y[:, 0] * 1.2
    shared = np.clip(simplex_grid(x_noise, y_noise, time * 0.5), -1, 1)

    rotations = [(-0.3, 0.3, 0.2), (-0.3, -0.3, -0.2), (-0.3, -0.3, 0.2)]
    offsets = [0.0, 1.57, 3.14]
    layer_noise = []
    local_lengths = []
    local_y = []
    for index, (rot_x, rot_y, rot_z) in enumerate(rotations):
        angle = time * rot_z
        ca = np.cos(angle)
        sa = np.sin(angle)
        noise_x = rot_x * ca - rot_y * sa
        noise_y = rot_x * sa + rot_y * ca
        local_x = uv_x + noise_x
        layer_y = uv_y + noise_y
        field = simplex_grid(
            local_x[0] * 1.2 + offsets[index],
            layer_y[:, 0] * 1.2 + offsets[index],
            time * 0.5 + offsets[index],
        )
        layer_noise.append(np.clip(field * 0.5 + 0.5, 0, 1))
        local_lengths.append(np.sqrt(local_x * local_x + layer_y * layer_y))
        local_y.append(layer_y)

    # The published fallback media is warmer than the worker's randomly-seeded
    # default palette: a bright yellow core, broad orange body and magenta edge.
    # These empirical HSL waypoints were selected by comparing hue distribution,
    # centroid and spread with that media. Runtime hue extraction remains a
    # separate canonical contract documented in the reverse notes; this baked
    # sprite intentionally matches the shipped visual fallback rather than one
    # random worker startup.
    bottom_start = hsl_unit(320)
    middle_start = hsl_unit(15)
    top_start = hsl_unit(40)
    bottom_end = hsl_unit(345)
    middle_end = hsl_unit(350)
    top_end = hsl_unit(40)
    colors = [bottom_start, middle_start, top_start, bottom_end, middle_end, top_end]

    # A fixed moderate band envelope reproduces the moving fallback media's
    # radial sparks. Runtime audio still controls playback speed/scale in Rust.
    audio = BAKED_AUDIO
    # The canonical shader starts compositing from the themed scalar
    # background (.0705 dark / .9607 light), not from transparent black.
    background_value = 0.9607 if light else 0.0705
    rgb = np.full((SIZE, SIZE, 3), background_value, dtype=np.float32)
    alpha_max = np.zeros((SIZE, SIZE), dtype=np.float32)
    for index in range(3):
        radius = (0.95 - 0.15 * index) + 0.3 * shared
        width = 0.8 - 0.2 * index
        spark_strength = (1.0 - 0.3 * index) * spark
        reactive_boost = audio[index] * 0.6 * 50.0 * spark_strength
        outer_radius = radius + width * 0.5 + spark_strength * (1.0 + reactive_boost)

        noise = layer_noise[index]
        local_len = local_lengths[index]
        distance_to_noise = np.abs(local_len - noise)
        inner_edge = noise + 1.1 + np.sin(time + offsets[index])
        alpha = 1.0 - flame_smoothstep(noise, inner_edge, local_len)
        outer_mask = 1.0 - flame_smoothstep(np.full_like(base_len, 0.5), outer_radius, base_len)
        alpha = np.clip(alpha * outer_mask, 0, 1)

        intensity = (
            0.15 * (1.0 - 0.75 * np.sin(time * 2.0 + offsets[index] * 0.5))
            + 0.3 * audio[index]
        )
        glow = intensity / (1.0 + 11.0 * distance_to_noise)
        vertical = local_y[index] * 2.0
        color1 = colors[index]
        color2 = colors[index + 3]
        color = np.empty((SIZE, SIZE, 3), dtype=np.float32)
        for channel in range(3):
            color[:, :, channel] = np.clip(
                color1[channel] * (1 - vertical) + color2[channel] * vertical + glow,
                0,
                1,
            )

        rgb = rgb * (1 - alpha[..., None]) + color * alpha[..., None]
        alpha_max = np.maximum(alpha_max, alpha)

    alpha = np.clip(alpha_max, 0, 1)
    edge_distance = 1 - np.maximum(np.abs(tx * 2 - 1), np.abs(ty * 2 - 1))
    alpha *= np.clip(edge_distance / 0.06, 0, 1) ** 0.85
    # The shader canvas is opaque because layer RGB is progressively composited
    # over the themed scalar background. Runtime <img> rendering, however, is
    # alpha-composited over the application panel. Convert the final canvas back
    # to straight-alpha before cropping: after interpolation and compositing this
    # reconstructs the same final RGB instead of darkening the wide low-alpha haze
    # a second time. This inversion is the reason the sprite keeps both RGB and A.
    # WebP lossless treats RGB in exactly-transparent pixels as undefined and
    # may replace it with large saturated runs. Those values can bleed back in
    # when the runtime scales the sprite. Keep an imperceptible alpha floor so
    # the encoder preserves the computed black transparent color instead.
    alpha = np.where(alpha < 0.004, 1.0 / 255.0, alpha)
    safe_alpha = np.maximum(alpha, 1e-3)
    straight_rgb = (np.clip(rgb, 0, 1) - background_value * (1.0 - alpha[..., None])) / safe_alpha[..., None]
    straight_rgb = np.clip(straight_rgb, 0, 1)
    rgba = np.dstack([straight_rgb, alpha])
    pixels = (rgba * 255).astype(np.uint8)
    # The published fallback media is framed tighter than the raw shader
    # simulation. Keep the measured central 64% crop: with correct alpha
    # compositing this reproduces the reference hot-core width/height ratio,
    # while horizontal frequency remains canonical rather than being stretched.
    crop = int(SIZE * 0.64)
    offset = (SIZE - crop) // 2
    image = Image.fromarray(pixels, "RGBA").crop((offset, offset, offset + crop, offset + crop))
    image = image.resize((SIZE, SIZE), Image.Resampling.BILINEAR)
    framed = np.asarray(image).astype(np.float32) / 255.0
    # On the near-black desktop canvas even a mathematically smooth magenta ramp
    # reads as polygonal because adjacent saturated steps have high contrast.
    # Apply a deterministic soft blur only to the dark sprite after resizing:
    # it preserves the measured angular contour and horizontal sparks while
    # removing the visible hard upper-magenta patch boundaries. The light sprite
    # already sits on a high-luminance background and does not need this pass.
    if not light:
        for channel in range(4):
            framed[:, :, channel] = gaussian_filter(
                framed[:, :, channel], sigma=1.6, mode="nearest"
            )
    edge_distance = 1 - np.maximum(np.abs(tx * 2 - 1), np.abs(ty * 2 - 1))
    framed[:, :, 3] *= np.clip(edge_distance / 0.055, 0, 1) ** 0.85
    return (framed * 255).astype(np.uint8)


def write_rgb_texture(name: str, rgba: np.ndarray) -> None:
    webp_path = OUT / f"{name}.webp"
    # Color detail is visually noise-like and compresses well; WebP keeps the
    # alpha channel lossless even for lossy color encoding.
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
    for variant in range(4):
        write_rgb_texture(f"flame-dark-{variant}", canonical_flame_rgba(False, variant))
        write_rgb_texture(f"flame-light-{variant}", canonical_flame_rgba(True, variant))


if __name__ == "__main__":
    main()
