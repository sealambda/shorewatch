"""Static float check (spec 23.2, ADR 0084): does a sealed body float, how deep, and which side faces up.

The outer surface is sampled as grid points. For an "up" direction u in the body frame, the waterline is
the plane below which the points displace the body's mass; the centre of buoyancy B is their mean. The
potential (G - B)·u is lowest in a stable floating attitude, so stable attitudes are its local minima
over a sphere of directions. Quasi-static only: no waves, no dynamics.
"""

from dataclasses import dataclass

import numpy as np
import pyvista as pv

RHO_FRESH = 1.0e-3  # g/mm³
RHO_SEA = 1.025e-3


@dataclass
class Attitude:
    up: np.ndarray  # body-frame unit vector pointing to the sky
    energy: float  # (G - B)·up in mm; lower is more stable
    draft: float  # mm of the body below the waterline
    freeboard: float  # mm of the body above it


def interior_points(surface: pv.PolyData, pitch: float = 1.0) -> np.ndarray:
    """Centres of the grid cells of size `pitch` (mm) that lie inside a closed surface."""
    lo, hi = np.array(surface.bounds[0::2]), np.array(surface.bounds[1::2])
    axes = [np.arange(a + pitch / 2, b, pitch) for a, b in zip(lo, hi)]
    grid = np.stack(np.meshgrid(*axes, indexing="ij"), axis=-1).reshape(-1, 3)
    inside = pv.PolyData(grid).select_interior_points(surface, check_surface=True)
    return grid[inside["selected_points"].view(bool)]


def directions(n: int) -> np.ndarray:
    """n near-uniform unit vectors (Fibonacci sphere)."""
    i = np.arange(n) + 0.5
    z = 1 - 2 * i / n
    r = np.sqrt(1 - z * z)
    phi = np.pi * (1 + 5**0.5) * i
    return np.stack([r * np.cos(phi), r * np.sin(phi), z], axis=1)


def attitudes(
    points: np.ndarray, cell_volume: float, mass: float, cog: np.ndarray, rho: float = RHO_FRESH, n: int = 1500
) -> list[Attitude]:
    """Stable floating attitudes, most stable first. Empty if the body sinks."""
    k = int(round(mass / rho / cell_volume))
    if k >= len(points):
        return []
    dirs = directions(n)
    found = []
    for u in dirs:
        proj = points @ u
        below = np.argpartition(proj, k)[:k]
        waterline = proj[below].max()
        b = points[below].mean(axis=0)
        found.append((float((cog - b) @ u), waterline - proj.min(), proj.max() - waterline))
    energy = np.array([f[0] for f in found])
    # A direction is a local minimum if no neighbour within ~3 grid spacings has lower energy.
    near = dirs @ dirs.T > np.cos(3 * np.sqrt(4 * np.pi / n))
    out = [Attitude(dirs[i], *found[i]) for i in range(n) if energy[i] <= energy[near[i]].min()]
    return sorted(out, key=lambda a: a.energy)


def reserve_buoyancy(points: np.ndarray, cell_volume: float, mass: float, rho: float = RHO_FRESH) -> float:
    """Fraction of the displaced volume left unused when floating: 0 means awash, negative means it sinks."""
    return 1 - mass / (rho * cell_volume * len(points))
