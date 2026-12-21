#!/usr/bin/env python3
"""Generate d:\\AntiCompose\\kora\\assets\\bin\\shapes.bin containing all 35
exact MD3e MaterialShapes ported from androidx.compose.material3.MaterialShapes
and androidx.graphics.shapes.

Binary format (little-endian):
  Header (8 bytes):
    magic:      b"KSHP" (4 bytes)
    version:    u16 = 1
    shapeCount: u16 = 35
  Directory (35 * 8 = 280 bytes):
    dataOffset: u32 (byte offset from file start)
    cubicCount: u16
    reserved:   u16 = 0
  Data:
    For each shape: cubicCount * 8 IEEE-754 f32 values
    (ax, ay, c1x, c1y, c2x, c2y, bx, by), normalized into [0, 1] x [0, 1]
    centered at (0.5, 0.5).
"""

from __future__ import annotations

import math
import os
import struct
from dataclasses import dataclass
from typing import Callable, List, Optional, Sequence, Tuple

DISTANCE_EPSILON = 1e-4
FLOAT_PI = math.pi
TWO_PI = 2.0 * math.pi


@dataclass(frozen=True)
class Point:
    x: float
    y: float

    def __add__(self, other: "Point") -> "Point":
        return Point(self.x + other.x, self.y + other.y)

    def __sub__(self, other: "Point") -> "Point":
        return Point(self.x - other.x, self.y - other.y)

    def __mul__(self, s: float) -> "Point":
        return Point(self.x * s, self.y * s)

    def __truediv__(self, s: float) -> "Point":
        return Point(self.x / s, self.y / s)

    def distance(self) -> float:
        return math.hypot(self.x, self.y)

    def dot(self, other: "Point") -> float:
        return self.x * other.x + self.y * other.y

    def dot_xy(self, ox: float, oy: float) -> float:
        return self.x * ox + self.y * oy

    def clockwise(self, other: "Point") -> bool:
        return self.x * other.y - self.y * other.x > 0.0

    def rotate90(self) -> "Point":
        return Point(-self.y, self.x)

    def direction(self) -> "Point":
        d = self.distance()
        if d <= 0.0:
            raise ValueError("Can't get the direction of a 0-length vector")
        return self / d

    def angle_degrees(self) -> float:
        return math.atan2(self.y, self.x) * 180.0 / FLOAT_PI

    def rotate_degrees(self, angle_deg: float, center: "Point") -> "Point":
        a = angle_deg / 360.0 * TWO_PI
        ox = self.x - center.x
        oy = self.y - center.y
        c = math.cos(a)
        s = math.sin(a)
        return Point(ox * c - oy * s + center.x, ox * s + oy * c + center.y)

    def transformed(self, f: Callable[[float, float], Tuple[float, float]]) -> "Point":
        nx, ny = f(self.x, self.y)
        return Point(nx, ny)


def distance(x: float, y: float) -> float:
    return math.hypot(x, y)


def direction_vector(x: float, y: float) -> Point:
    d = distance(x, y)
    if d <= 0.0:
        raise ValueError("Required distance greater than zero")
    return Point(x / d, y / d)


def radial_to_cartesian(radius: float, angle_rad: float, center: Point = Point(0.0, 0.0)) -> Point:
    return Point(math.cos(angle_rad) * radius + center.x, math.sin(angle_rad) * radius + center.y)


def interpolate(start: float, stop: float, fraction: float) -> float:
    return (1.0 - fraction) * start + fraction * stop


def interpolate_pt(start: Point, stop: Point, fraction: float) -> Point:
    return Point(interpolate(start.x, stop.x, fraction), interpolate(start.y, stop.y, fraction))


def convex(prev_v: Point, curr_v: Point, next_v: Point) -> bool:
    return (curr_v - prev_v).clockwise(next_v - curr_v)


@dataclass(frozen=True)
class CornerRounding:
    radius: float = 0.0
    smoothing: float = 0.0


UNROUNDED = CornerRounding(0.0, 0.0)


@dataclass
class Cubic:
    points: List[float]  # 8 floats: a0x, a0y, c0x, c0y, c1x, c1y, a1x, a1y

    @property
    def a0x(self) -> float: return self.points[0]
    @property
    def a0y(self) -> float: return self.points[1]
    @property
    def c0x(self) -> float: return self.points[2]
    @property
    def c0y(self) -> float: return self.points[3]
    @property
    def c1x(self) -> float: return self.points[4]
    @property
    def c1y(self) -> float: return self.points[5]
    @property
    def a1x(self) -> float: return self.points[6]
    @property
    def a1y(self) -> float: return self.points[7]

    @staticmethod
    def from_points(a0: Point, c0: Point, c1: Point, a1: Point) -> "Cubic":
        return Cubic([a0.x, a0.y, c0.x, c0.y, c1.x, c1.y, a1.x, a1.y])

    @staticmethod
    def straight_line(x0: float, y0: float, x1: float, y1: float) -> "Cubic":
        return Cubic([
            x0, y0,
            interpolate(x0, x1, 1.0 / 3.0), interpolate(y0, y1, 1.0 / 3.0),
            interpolate(x0, x1, 2.0 / 3.0), interpolate(y0, y1, 2.0 / 3.0),
            x1, y1,
        ])

    @staticmethod
    def circular_arc(cx: float, cy: float, x0: float, y0: float, x1: float, y1: float) -> "Cubic":
        p0d = direction_vector(x0 - cx, y0 - cy)
        p1d = direction_vector(x1 - cx, y1 - cy)
        rot_p0 = p0d.rotate90()
        rot_p1 = p1d.rotate90()
        cw = rot_p0.dot_xy(x1 - cx, y1 - cy) >= 0.0
        cosa = p0d.dot(p1d)
        if cosa > 0.999:
            return Cubic.straight_line(x0, y0, x1, y1)
        one_minus = max(1e-12, 1.0 - cosa)
        k = (
            distance(x0 - cx, y0 - cy)
            * (4.0 / 3.0)
            * (math.sqrt(max(0.0, 2.0 * one_minus)) - math.sqrt(max(0.0, 1.0 - cosa * cosa)))
            / one_minus
            * (1.0 if cw else -1.0)
        )
        return Cubic([
            x0, y0,
            x0 + rot_p0.x * k, y0 + rot_p0.y * k,
            x1 - rot_p1.x * k, y1 - rot_p1.y * k,
            x1, y1,
        ])

    def point_on_curve(self, t: float) -> Point:
        u = 1.0 - t
        return Point(
            self.a0x * (u * u * u)
            + self.c0x * (3.0 * t * u * u)
            + self.c1x * (3.0 * t * t * u)
            + self.a1x * (t * t * t),
            self.a0y * (u * u * u)
            + self.c0y * (3.0 * t * u * u)
            + self.c1y * (3.0 * t * t * u)
            + self.a1y * (t * t * t),
        )

    def zero_length(self) -> bool:
        return abs(self.a0x - self.a1x) < DISTANCE_EPSILON and abs(self.a0y - self.a1y) < DISTANCE_EPSILON

    def reverse(self) -> "Cubic":
        p = self.points
        return Cubic([p[6], p[7], p[4], p[5], p[2], p[3], p[0], p[1]])

    def split(self, t: float) -> Tuple["Cubic", "Cubic"]:
        u = 1.0 - t
        pt = self.point_on_curve(t)
        c1 = Cubic([
            self.a0x, self.a0y,
            self.a0x * u + self.c0x * t, self.a0y * u + self.c0y * t,
            self.a0x * (u * u) + self.c0x * (2.0 * u * t) + self.c1x * (t * t),
            self.a0y * (u * u) + self.c0y * (2.0 * u * t) + self.c1y * (t * t),
            pt.x, pt.y,
        ])
        c2 = Cubic([
            pt.x, pt.y,
            self.c0x * (u * u) + self.c1x * (2.0 * u * t) + self.a1x * (t * t),
            self.c0y * (u * u) + self.c1y * (2.0 * u * t) + self.a1y * (t * t),
            self.c1x * u + self.a1x * t, self.c1y * u + self.a1y * t,
            self.a1x, self.a1y,
        ])
        return c1, c2

    def transformed(self, f: Callable[[float, float], Tuple[float, float]]) -> "Cubic":
        p = self.points
        out = []
        for i in range(0, 8, 2):
            nx, ny = f(p[i], p[i + 1])
            out.extend([nx, ny])
        return Cubic(out)

    def bounds_approx(self) -> Tuple[float, float, float, float]:
        if self.zero_length():
            return (self.a0x, self.a0y, self.a0x, self.a0y)
        xs = (self.a0x, self.c0x, self.c1x, self.a1x)
        ys = (self.a0y, self.c0y, self.c1y, self.a1y)
        return (min(xs), min(ys), max(xs), max(ys))


@dataclass
class Feature:
    cubics: List[Cubic]
    is_edge: bool
    convex_flag: bool = True

    def transformed(self, f: Callable[[float, float], Tuple[float, float]]) -> "Feature":
        return Feature([c.transformed(f) for c in self.cubics], self.is_edge, self.convex_flag)


def line_intersection(p0: Point, d0: Point, p1: Point, d1: Point) -> Optional[Point]:
    rotated_d1 = d1.rotate90()
    den = d0.dot(rotated_d1)
    if abs(den) < DISTANCE_EPSILON:
        return None
    num = (p1 - p0).dot(rotated_d1)
    if abs(den) < DISTANCE_EPSILON * abs(num):
        return None
    k = num / den
    return p0 + d0 * k


class RoundedCorner:
    def __init__(self, p0: Point, p1: Point, p2: Point, rounding: Optional[CornerRounding]):
        self.p0 = p0
        self.p1 = p1
        self.p2 = p2
        v01 = p0 - p1
        v21 = p2 - p1
        d01 = v01.distance()
        d21 = v21.distance()
        if d01 > 0.0 and d21 > 0.0:
            self.d1 = v01 / d01
            self.d2 = v21 / d21
            self.corner_radius = rounding.radius if rounding is not None else 0.0
            self.smoothing = rounding.smoothing if rounding is not None else 0.0
            self.cos_angle = self.d1.dot(self.d2)
            self.sin_angle = math.sqrt(max(0.0, 1.0 - self.cos_angle * self.cos_angle))
            if self.sin_angle > 1e-3:
                self.expected_round_cut = self.corner_radius * (self.cos_angle + 1.0) / self.sin_angle
            else:
                self.expected_round_cut = 0.0
        else:
            self.d1 = Point(0.0, 0.0)
            self.d2 = Point(0.0, 0.0)
            self.corner_radius = 0.0
            self.smoothing = 0.0
            self.cos_angle = 0.0
            self.sin_angle = 0.0
            self.expected_round_cut = 0.0
        self.center = Point(0.0, 0.0)

    @property
    def expected_cut(self) -> float:
        return (1.0 + self.smoothing) * self.expected_round_cut

    def _actual_smoothing(self, allowed_cut: float) -> float:
        if allowed_cut > self.expected_cut:
            return self.smoothing
        elif allowed_cut > self.expected_round_cut:
            return (
                self.smoothing
                * (allowed_cut - self.expected_round_cut)
                / (self.expected_cut - self.expected_round_cut)
            )
        else:
            return 0.0

    def _compute_flanking_curve(
        self,
        actual_round_cut: float,
        actual_smoothing: float,
        corner: Point,
        side_start: Point,
        circle_seg_int: Point,
        other_circle_seg_int: Point,
        circle_center: Point,
        actual_r: float,
    ) -> Cubic:
        side_dir = (side_start - corner).direction()
        curve_start = corner + side_dir * actual_round_cut * (1.0 + actual_smoothing)
        p = interpolate_pt(
            circle_seg_int,
            (circle_seg_int + other_circle_seg_int) / 2.0,
            actual_smoothing,
        )
        curve_end = circle_center + direction_vector(p.x - circle_center.x, p.y - circle_center.y) * actual_r
        circle_tangent = (curve_end - circle_center).rotate90()
        anchor_end = line_intersection(side_start, side_dir, curve_end, circle_tangent)
        if anchor_end is None:
            anchor_end = circle_seg_int
        anchor_start = (curve_start + anchor_end * 2.0) / 3.0
        return Cubic.from_points(curve_start, anchor_start, anchor_end, curve_end)

    def get_cubics(self, allowed_cut0: float, allowed_cut1: float) -> List[Cubic]:
        allowed_cut = min(allowed_cut0, allowed_cut1)
        if (
            self.expected_round_cut < DISTANCE_EPSILON
            or allowed_cut < DISTANCE_EPSILON
            or self.corner_radius < DISTANCE_EPSILON
        ):
            self.center = self.p1
            return [Cubic.straight_line(self.p1.x, self.p1.y, self.p1.x, self.p1.y)]
        actual_round_cut = min(allowed_cut, self.expected_round_cut)
        actual_smoothing0 = self._actual_smoothing(allowed_cut0)
        actual_smoothing1 = self._actual_smoothing(allowed_cut1)
        actual_r = self.corner_radius * actual_round_cut / self.expected_round_cut
        center_dist = math.sqrt(actual_r * actual_r + actual_round_cut * actual_round_cut)
        self.center = self.p1 + ((self.d1 + self.d2) / 2.0).direction() * center_dist
        ci0 = self.p1 + self.d1 * actual_round_cut
        ci2 = self.p1 + self.d2 * actual_round_cut
        flanking0 = self._compute_flanking_curve(
            actual_round_cut, actual_smoothing0, self.p1, self.p0, ci0, ci2, self.center, actual_r
        )
        flanking2 = self._compute_flanking_curve(
            actual_round_cut, actual_smoothing1, self.p1, self.p2, ci2, ci0, self.center, actual_r
        ).reverse()
        return [
            flanking0,
            Cubic.circular_arc(
                self.center.x, self.center.y,
                flanking0.a1x, flanking0.a1y,
                flanking2.a0x, flanking2.a0y,
            ),
            flanking2,
        ]


class RoundedPolygon:
    def __init__(self, features: List[Feature], center: Point):
        self.features = features
        self.center = center
        self.cubics = self._build_cubics()
        self._validate_contiguous()

    def _build_cubics(self) -> List[Cubic]:
        out: List[Cubic] = []
        first_cubic: Optional[Cubic] = None
        last_cubic: Optional[Cubic] = None
        first_split_start: Optional[List[Cubic]] = None
        first_split_end: Optional[List[Cubic]] = None
        if self.features and len(self.features[0].cubics) == 3:
            center_cubic = self.features[0].cubics[1]
            start, end = center_cubic.split(0.5)
            first_split_start = [self.features[0].cubics[0], start]
            first_split_end = [end, self.features[0].cubics[2]]
        nf = len(self.features)
        for i in range(nf + 1):
            if i == 0 and first_split_end is not None:
                feature_cubics = first_split_end
            elif i == nf:
                if first_split_start is not None:
                    feature_cubics = first_split_start
                else:
                    break
            else:
                feature_cubics = self.features[i].cubics
            for cubic in feature_cubics:
                if not cubic.zero_length():
                    if last_cubic is not None:
                        out.append(last_cubic)
                    last_cubic = cubic
                    if first_cubic is None:
                        first_cubic = cubic
                else:
                    if last_cubic is not None:
                        pts = list(last_cubic.points)
                        pts[6] = cubic.a1x
                        pts[7] = cubic.a1y
                        last_cubic = Cubic(pts)
        if last_cubic is not None and first_cubic is not None:
            out.append(Cubic([
                last_cubic.a0x, last_cubic.a0y,
                last_cubic.c0x, last_cubic.c0y,
                last_cubic.c1x, last_cubic.c1y,
                first_cubic.a0x, first_cubic.a0y,
            ]))
        else:
            cx, cy = self.center.x, self.center.y
            out.append(Cubic([cx, cy, cx, cy, cx, cy, cx, cy]))
        return out

    def _validate_contiguous(self) -> None:
        prev = self.cubics[-1]
        for idx, c in enumerate(self.cubics):
            if abs(c.a0x - prev.a1x) > DISTANCE_EPSILON or abs(c.a0y - prev.a1y) > DISTANCE_EPSILON:
                raise ValueError(
                    f"Discontinuous cubic at index {idx}: ({c.a0x}, {c.a0y}) vs ({prev.a1x}, {prev.a1y})"
                )
            prev = c

    def transformed(self, f: Callable[[float, float], Tuple[float, float]]) -> "RoundedPolygon":
        return RoundedPolygon([feat.transformed(f) for feat in self.features], self.center.transformed(f))

    def calculate_bounds(self) -> Tuple[float, float, float, float]:
        min_x = math.inf
        min_y = math.inf
        max_x = -math.inf
        max_y = -math.inf
        for c in self.cubics:
            bx0, by0, bx1, by1 = c.bounds_approx()
            if bx0 < min_x: min_x = bx0
            if by0 < min_y: min_y = by0
            if bx1 > max_x: max_x = bx1
            if by1 > max_y: max_y = by1
        return (min_x, min_y, max_x, max_y)

    def normalized(self) -> "RoundedPolygon":
        min_x, min_y, max_x, max_y = self.calculate_bounds()
        width = max_x - min_x
        height = max_y - min_y
        side = max(width, height)
        offset_x = (side - width) / 2.0 - min_x
        offset_y = (side - height) / 2.0 - min_y
        return self.transformed(lambda x, y: ((x + offset_x) / side, (y + offset_y) / side))


def make_rounded_polygon_vertices(
    vertices: Sequence[float],
    rounding: CornerRounding = UNROUNDED,
    per_vertex_rounding: Optional[Sequence[CornerRounding]] = None,
    center_x: Optional[float] = None,
    center_y: Optional[float] = None,
) -> RoundedPolygon:
    assert len(vertices) >= 6 and len(vertices) % 2 == 0
    n = len(vertices) // 2
    assert per_vertex_rounding is None or len(per_vertex_rounding) == n
    rounded_corners: List[RoundedCorner] = []
    for i in range(n):
        vr = per_vertex_rounding[i] if per_vertex_rounding is not None else rounding
        pi = ((i + n - 1) % n) * 2
        ni = ((i + 1) % n) * 2
        rounded_corners.append(
            RoundedCorner(
                Point(vertices[pi], vertices[pi + 1]),
                Point(vertices[i * 2], vertices[i * 2 + 1]),
                Point(vertices[ni], vertices[ni + 1]),
                vr,
            )
        )
    cut_adjusts: List[Tuple[float, float]] = []
    for ix in range(n):
        nxt = (ix + 1) % n
        exp_round = rounded_corners[ix].expected_round_cut + rounded_corners[nxt].expected_round_cut
        exp_cut = rounded_corners[ix].expected_cut + rounded_corners[nxt].expected_cut
        side_size = distance(
            vertices[ix * 2] - vertices[nxt * 2],
            vertices[ix * 2 + 1] - vertices[nxt * 2 + 1],
        )
        if exp_round > side_size:
            cut_adjusts.append((side_size / exp_round, 0.0))
        elif exp_cut > side_size:
            cut_adjusts.append((1.0, (side_size - exp_round) / (exp_cut - exp_round)))
        else:
            cut_adjusts.append((1.0, 1.0))
    corners: List[List[Cubic]] = []
    for i in range(n):
        allowed = []
        for delta in (0, 1):
            rc_ratio, c_ratio = cut_adjusts[(i + n - 1 + delta) % n]
            allowed.append(
                rounded_corners[i].expected_round_cut * rc_ratio
                + (rounded_corners[i].expected_cut - rounded_corners[i].expected_round_cut) * c_ratio
            )
        corners.append(rounded_corners[i].get_cubics(allowed[0], allowed[1]))
    temp_features: List[Feature] = []
    for i in range(n):
        prev_idx = (i + n - 1) % n
        next_idx = (i + 1) % n
        cv = convex(
            Point(vertices[prev_idx * 2], vertices[prev_idx * 2 + 1]),
            Point(vertices[i * 2], vertices[i * 2 + 1]),
            Point(vertices[next_idx * 2], vertices[next_idx * 2 + 1]),
        )
        temp_features.append(Feature(corners[i], is_edge=False, convex_flag=cv))
        nxt_c = corners[(i + 1) % n]
        temp_features.append(Feature([
            Cubic.straight_line(corners[i][-1].a1x, corners[i][-1].a1y, nxt_c[0].a0x, nxt_c[0].a0y)
        ], is_edge=True))
    if center_x is None or center_y is None:
        all_ax = [c.a0x for f in temp_features for c in f.cubics]
        all_ay = [c.a0y for f in temp_features for c in f.cubics]
        cx = sum(all_ax) / len(all_ax) if center_x is None else center_x
        cy = sum(all_ay) / len(all_ay) if center_y is None else center_y
    else:
        cx, cy = center_x, center_y
    return RoundedPolygon(temp_features, Point(cx, cy))


def poly_regular(
    num_vertices: int,
    radius: float = 1.0,
    center_x: float = 0.0,
    center_y: float = 0.0,
    rounding: CornerRounding = UNROUNDED,
    per_vertex_rounding: Optional[Sequence[CornerRounding]] = None,
) -> RoundedPolygon:
    verts: List[float] = []
    for i in range(num_vertices):
        v = radial_to_cartesian(radius, FLOAT_PI / num_vertices * 2.0 * i, Point(center_x, center_y))
        verts.extend([v.x, v.y])
    return make_rounded_polygon_vertices(verts, rounding, per_vertex_rounding, center_x, center_y)


def poly_circle(num_vertices: int = 8, radius: float = 1.0) -> RoundedPolygon:
    theta = FLOAT_PI / num_vertices
    polygon_radius = radius / math.cos(theta)
    return poly_regular(num_vertices, radius=polygon_radius, rounding=CornerRounding(radius))


def poly_rectangle(
    width: float = 2.0,
    height: float = 2.0,
    rounding: CornerRounding = UNROUNDED,
    per_vertex_rounding: Optional[Sequence[CornerRounding]] = None,
) -> RoundedPolygon:
    left, right = -width / 2.0, width / 2.0
    top, bottom = -height / 2.0, height / 2.0
    verts = [right, bottom, left, bottom, left, top, right, top]
    return make_rounded_polygon_vertices(verts, rounding, per_vertex_rounding, 0.0, 0.0)


def poly_star(
    num_vertices_per_radius: int,
    radius: float = 1.0,
    inner_radius: float = 0.5,
    rounding: CornerRounding = UNROUNDED,
) -> RoundedPolygon:
    verts: List[float] = []
    for i in range(num_vertices_per_radius):
        v = radial_to_cartesian(radius, FLOAT_PI / num_vertices_per_radius * (2 * i))
        verts.extend([v.x, v.y])
        v = radial_to_cartesian(inner_radius, FLOAT_PI / num_vertices_per_radius * (2 * i + 1))
        verts.extend([v.x, v.y])
    return make_rounded_polygon_vertices(verts, rounding, None, 0.0, 0.0)


def rotate_z(deg: float) -> Callable[[float, float], Tuple[float, float]]:
    a = deg / 360.0 * TWO_PI
    c = math.cos(a)
    s = math.sin(a)
    return lambda x, y: (x * c - y * s, x * s + y * c)


def scale_xy(sx: float, sy: float) -> Callable[[float, float], Tuple[float, float]]:
    return lambda x, y: (x * sx, y * sy)


def do_repeat(
    points: Sequence[Tuple[float, float, CornerRounding]],
    reps: int,
    center: Point = Point(0.5, 0.5),
    mirroring: bool = False,
) -> List[Tuple[Point, CornerRounding]]:
    pts = [(Point(x, y), r) for (x, y, r) in points]
    if mirroring:
        out: List[Tuple[Point, CornerRounding]] = []
        angles = [(p - center).angle_degrees() for p, _ in pts]
        dists = [(p - center).distance() for p, _ in pts]
        actual_reps = reps * 2
        section_angle = 360.0 / actual_reps
        n = len(pts)
        for rep in range(actual_reps):
            for index in range(n):
                i = index if rep % 2 == 0 else (n - 1 - index)
                if i > 0 or rep % 2 == 0:
                    deg = section_angle * rep + (
                        angles[i] if rep % 2 == 0 else section_angle - angles[i] + 2.0 * angles[0]
                    )
                    a = deg / 360.0 * TWO_PI
                    fp = Point(math.cos(a) * dists[i] + center.x, math.sin(a) * dists[i] + center.y)
                    out.append((fp, pts[i][1]))
        return out
    else:
        out = []
        np = len(pts)
        for it in range(np * reps):
            src_p, src_r = pts[it % np]
            out.append((src_p.rotate_degrees((it // np) * 360.0 / reps, center), src_r))
        return out


def custom_polygon(
    points: Sequence[Tuple[float, float, CornerRounding]],
    reps: int,
    center: Point = Point(0.5, 0.5),
    mirroring: bool = False,
) -> RoundedPolygon:
    actual = do_repeat(points, reps, center, mirroring)
    verts: List[float] = []
    roundings: List[CornerRounding] = []
    for p, r in actual:
        verts.extend([p.x, p.y])
        roundings.append(r)
    return make_rounded_polygon_vertices(verts, UNROUNDED, roundings, center.x, center.y)


def build_all_shapes() -> List[Tuple[str, RoundedPolygon]]:
    r15 = CornerRounding(0.15)
    r20 = CornerRounding(0.20)
    r30 = CornerRounding(0.30)
    r50 = CornerRounding(0.50)
    r100 = CornerRounding(1.00)
    rot_neg45 = rotate_z(-45.0)
    rot_neg90 = rotate_z(-90.0)
    rot_neg135 = rotate_z(-135.0)
    U = UNROUNDED
    R = CornerRounding

    # Exact order matching MaterialShapes.kt companion object (0..34)
    defs: List[Tuple[str, Callable[[], RoundedPolygon]]] = [
        ("Circle", lambda: poly_circle(10)),
        ("Square", lambda: poly_rectangle(1.0, 1.0, rounding=r30)),
        ("Slanted", lambda: custom_polygon([
            (0.926, 0.970, R(0.189, 0.811)),
            (-0.021, 0.967, R(0.187, 0.057)),
        ], 2)),
        ("Arch", lambda: poly_regular(4, per_vertex_rounding=[r100, r100, r20, r20]).transformed(rot_neg135)),
        ("Fan", lambda: custom_polygon([
            (1.004, 1.000, R(0.148, 0.417)),
            (0.000, 1.000, R(0.151)),
            (0.000, -0.003, R(0.148)),
            (0.978, 0.020, R(0.803)),
        ], 1)),
        ("Arrow", lambda: custom_polygon([
            (0.500, 0.892, R(0.313)),
            (-0.216, 1.050, R(0.207)),
            (0.499, -0.160, R(0.215, 1.000)),
            (1.225, 1.060, R(0.211)),
        ], 1)),
        ("SemiCircle", lambda: poly_rectangle(1.6, 1.0, per_vertex_rounding=[r20, r20, r100, r100])),
        ("Oval", lambda: poly_circle(8).transformed(scale_xy(1.0, 0.64)).transformed(rot_neg45)),
        ("Pill", lambda: custom_polygon([
            (0.961, 0.039, R(0.426)),
            (1.001, 0.428, U),
            (1.000, 0.609, R(1.000)),
        ], 2, mirroring=True)),
        ("Triangle", lambda: poly_regular(3, rounding=r20).transformed(rot_neg90)),
        ("Diamond", lambda: custom_polygon([
            (0.500, 1.096, R(0.151, 0.524)),
            (0.040, 0.500, R(0.159)),
        ], 2)),
        ("ClamShell", lambda: custom_polygon([
            (0.171, 0.841, R(0.159)),
            (-0.020, 0.500, R(0.140)),
            (0.170, 0.159, R(0.159)),
        ], 2)),
        ("Pentagon", lambda: custom_polygon([
            (0.500, -0.009, R(0.172)),
            (1.030, 0.365, R(0.164)),
            (0.828, 0.970, R(0.169)),
        ], 1, mirroring=True)),
        ("Gem", lambda: custom_polygon([
            (0.499, 1.023, R(0.241, 0.778)),
            (-0.005, 0.792, R(0.208)),
            (0.073, 0.258, R(0.228)),
            (0.433, -0.000, R(0.491)),
        ], 1, mirroring=True)),
        ("Sunny", lambda: poly_star(8, inner_radius=0.8, rounding=r15)),
        ("VerySunny", lambda: custom_polygon([
            (0.500, 1.080, R(0.085)),
            (0.358, 0.843, R(0.085)),
        ], 8)),
        ("Cookie4Sided", lambda: custom_polygon([
            (1.237, 1.236, R(0.258)),
            (0.500, 0.918, R(0.233)),
        ], 4)),
        ("Cookie6Sided", lambda: custom_polygon([
            (0.723, 0.884, R(0.394)),
            (0.500, 1.099, R(0.398)),
        ], 6)),
        ("Cookie7Sided", lambda: poly_star(7, inner_radius=0.75, rounding=r50).transformed(rot_neg90)),
        ("Cookie9Sided", lambda: poly_star(9, inner_radius=0.8, rounding=r50).transformed(rot_neg90)),
        ("Cookie12Sided", lambda: poly_star(12, inner_radius=0.8, rounding=r50).transformed(rot_neg90)),
        ("Ghostish", lambda: custom_polygon([
            (0.500, 0.0, R(1.000)),
            (1.0, 0.0, R(1.000)),
            (1.0, 1.140, R(0.254, 0.106)),
            (0.575, 0.906, R(0.253)),
        ], 1, mirroring=True)),
        ("Clover4Leaf", lambda: custom_polygon([
            (0.500, 0.074, U),
            (0.725, -0.099, R(0.476)),
        ], 4, mirroring=True)),
        ("Clover8Leaf", lambda: custom_polygon([
            (0.500, 0.036, U),
            (0.758, -0.101, R(0.209)),
        ], 8)),
        ("Burst", lambda: custom_polygon([
            (0.500, -0.006, R(0.006)),
            (0.592, 0.158, R(0.006)),
        ], 12)),
        ("SoftBurst", lambda: custom_polygon([
            (0.193, 0.277, R(0.053)),
            (0.176, 0.055, R(0.053)),
        ], 10)),
        ("Boom", lambda: custom_polygon([
            (0.457, 0.296, R(0.007)),
            (0.500, -0.051, R(0.007)),
        ], 15)),
        ("SoftBoom", lambda: custom_polygon([
            (0.733, 0.454, U),
            (0.839, 0.437, R(0.532)),
            (0.949, 0.449, R(0.439, 1.000)),
            (0.998, 0.478, R(0.174)),
        ], 16, mirroring=True)),
        ("Flower", lambda: custom_polygon([
            (0.370, 0.187, U),
            (0.416, 0.049, R(0.381)),
            (0.479, 0.001, R(0.095)),
        ], 8, mirroring=True)),
        ("Puffy", lambda: custom_polygon([
            (0.500, 0.053, U),
            (0.545, -0.040, R(0.405)),
            (0.670, -0.035, R(0.426)),
            (0.717, 0.066, R(0.574)),
            (0.722, 0.128, U),
            (0.777, 0.002, R(0.360)),
            (0.914, 0.149, R(0.660)),
            (0.926, 0.289, R(0.660)),
            (0.881, 0.346, U),
            (0.940, 0.344, R(0.126)),
            (1.003, 0.437, R(0.255)),
        ], 2, mirroring=True).transformed(scale_xy(1.0, 0.742))),
        ("PuffyDiamond", lambda: custom_polygon([
            (0.870, 0.130, R(0.146)),
            (0.818, 0.357, U),
            (1.000, 0.332, R(0.853)),
        ], 4, mirroring=True)),
        ("PixelCircle", lambda: custom_polygon([
            (0.500, 0.000, U),
            (0.704, 0.000, U),
            (0.704, 0.065, U),
            (0.843, 0.065, U),
            (0.843, 0.148, U),
            (0.926, 0.148, U),
            (0.926, 0.296, U),
            (1.000, 0.296, U),
        ], 2, mirroring=True)),
        ("PixelTriangle", lambda: custom_polygon([
            (0.110, 0.500, U),
            (0.113, 0.000, U),
            (0.287, 0.000, U),
            (0.287, 0.087, U),
            (0.421, 0.087, U),
            (0.421, 0.170, U),
            (0.560, 0.170, U),
            (0.560, 0.265, U),
            (0.674, 0.265, U),
            (0.675, 0.344, U),
            (0.789, 0.344, U),
            (0.789, 0.439, U),
            (0.888, 0.439, U),
        ], 1, mirroring=True)),
        ("Bun", lambda: custom_polygon([
            (0.796, 0.500, U),
            (0.853, 0.518, R(1.0)),
            (0.992, 0.631, R(1.0)),
            (0.968, 1.000, R(1.0)),
        ], 2, mirroring=True)),
        ("Heart", lambda: custom_polygon([
            (0.500, 0.268, R(0.016)),
            (0.792, -0.066, R(0.958)),
            (1.064, 0.276, R(1.000)),
            (0.501, 0.946, R(0.129)),
        ], 1, mirroring=True)),
    ]
    assert len(defs) == 35
    return [(name, fn().normalized()) for name, fn in defs]


def verify_and_write(out_path: str) -> None:
    shapes = build_all_shapes()
    header_size = 8
    dir_size = len(shapes) * 8
    offset = header_size + dir_size
    directory = bytearray()
    data = bytearray()

    for idx, (name, poly) in enumerate(shapes):
        cubics = poly.cubics
        if len(cubics) < 2:
            raise ValueError(f"Shape {idx} ({name}) has too few cubics: {len(cubics)}")
        # Check bounds, finiteness, non-degenerate, and closure
        min_x = min_y = math.inf
        max_x = max_y = -math.inf
        max_gap = 0.0
        for ci, c in enumerate(cubics):
            for v in c.points:
                if not math.isfinite(v):
                    raise ValueError(f"Non-finite coord in {name}[{ci}]")
                if v < -1e-4 or v > 1.0 + 1e-4:
                    raise ValueError(f"Out-of-bounds coord {v} in {name}[{ci}]")
            bx0, by0, bx1, by1 = c.bounds_approx()
            min_x = min(min_x, bx0)
            min_y = min(min_y, by0)
            max_x = max(max_x, bx1)
            max_y = max(max_y, by1)
            if c.zero_length():
                raise ValueError(f"Zero-length cubic in {name}[{ci}]")
            prev = cubics[ci - 1]
            gap = math.hypot(c.a0x - prev.a1x, c.a0y - prev.a1y)
            if gap > max_gap:
                max_gap = gap
        if max_gap > 1e-4:
            raise ValueError(f"Shape {name} closure gap too large: {max_gap}")
        # Pack directory entry
        directory.extend(struct.pack("<IHH", offset, len(cubics), 0))
        # Clamp tiny FP overshoot to [0.0, 1.0] before packing f32
        for c in cubics:
            clamped = [max(0.0, min(1.0, v)) for v in c.points]
            data.extend(struct.pack("<8f", *clamped))
        offset += len(cubics) * 32
        cx = (min_x + max_x) * 0.5
        cy = (min_y + max_y) * 0.5
        print(
            f"  [{idx:2d}] {name:14s} cubics={len(cubics):3d} "
            f"bbox=({min_x:.3f},{min_y:.3f})..({max_x:.3f},{max_y:.3f}) "
            f"center=({cx:.3f},{cy:.3f}) maxGap={max_gap:.2e}"
        )

    header = struct.pack("<4sHH", b"KSHP", 1, len(shapes))
    os.makedirs(os.path.dirname(out_path), exist_ok=True)
    blob = header + directory + data
    with open(out_path, "wb") as f:
        f.write(blob)
    print(f"Wrote {out_path}: {len(blob)} bytes ({len(shapes)} shapes)")


if __name__ == "__main__":
    verify_and_write(r"d:\AntiCompose\kora\assets\bin\shapes.bin")
