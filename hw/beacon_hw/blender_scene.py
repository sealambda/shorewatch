"""Runs inside Blender (`blender -b --factory-startup -P blender_scene.py -- job.json`), not in the hw venv.

Cycles path-traces every 3D view `images.py` asks for: KiCad's GLB of the board, the enclosure's STLs, lit by
Blender's bundled studio HDRI (offline), on a transparent film with a shadow-catcher floor. Units are metres; the
frame is board3d's (x right, y = -KiCad y, z up), which is what Blender's glTF importer gives for KiCad's GLB.
"""

import json
import math
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector

job = json.loads(Path(sys.argv[sys.argv.index("--") + 1]).read_text())
scene = bpy.context.scene
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


def principled(name, colour, metallic=0.0, roughness=0.5, transmission=0.0, coat=0.0):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (*colour, 1.0)
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Roughness"].default_value = roughness
    bsdf.inputs["Transmission Weight"].default_value = transmission
    bsdf.inputs["Coat Weight"].default_value = coat
    return mat


# Linear RGB. Resin: spec 23 E5 asks for a translucent high-visibility shell (M8: resin dyed yellow).
MATERIALS = {
    "resin": dict(colour=(1.0, 0.7, 0.0), roughness=0.3, transmission=0.35, coat=0.4),
    "metal": dict(colour=(0.75, 0.75, 0.76), metallic=1.0, roughness=0.3),
    "white": dict(colour=(0.8, 0.8, 0.78), roughness=0.5),
    "pouch": dict(colour=(0.72, 0.73, 0.75), metallic=0.85, roughness=0.38),
    "dark": dict(colour=(0.03, 0.03, 0.035), roughness=0.45),
}
mats = {k: principled(k, **v) for k, v in MATERIALS.items()}

# --- The board -------------------------------------------------------------------------------------------------
before = set(bpy.data.objects)
bpy.ops.import_scene.gltf(filepath=job["glb"])
board = [o for o in bpy.data.objects if o not in before]
# One pivot for the whole board, so a view can lift it into the enclosure or turn it over.
pivot = bpy.data.objects.new("board", None)
bpy.context.scene.collection.objects.link(pivot)
for o in [o for o in board if o.parent is None]:
    o.parent = pivot

COPPER = (0.955, 0.638, 0.538)
# The board's own materials (its root node "Node_0" in KiCad's GLB), not its parts'.
board_mats = {
    s.material.name
    for o in board
    if o.name == "Node_0" or (o.parent and o.parent.name == "Node_0")
    for s in o.material_slots
    if s.material
}
print("board materials:", sorted(board_mats))

# Some vendor STEPs carry inverted faces (the JST connector's inlaid logo renders dark); parts are closed solids,
# so their normals can be made consistent. The board's own layers are open sheets and stay as KiCad wrote them.
for me in {
    o.data for o in board if o.type == "MESH" and o.name != "Node_0" and not (o.parent and o.parent.name == "Node_0")
}:
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()

# KiCad writes every model colour as metallic 1, roughness 1. Bright greys and golds are metal (leads, terminals,
# shields, plating); the rest are bodies (epoxy, ceramic, plastic). The official RAK4630 STEP is neon green with
# salmon U.FL sockets: give it a real module's finish.
for m in bpy.data.materials:
    if not m.use_nodes or "Principled BSDF" not in m.node_tree.nodes:
        continue
    b = m.node_tree.nodes["Principled BSDF"]
    r, g, bl, _ = b.inputs["Base Color"].default_value
    hi, lo = max(r, g, bl), min(r, g, bl)
    if g > 0.15 and r < 0.1 and bl < 0.1:  # module carrier PCBs (RAK4630, MAX-M10S): pure green in their STEPs
        b.inputs["Base Color"].default_value = (0.012, 0.09, 0.035, 1.0)
        b.inputs["Metallic"].default_value, b.inputs["Roughness"].default_value = 0.0, 0.3
    elif r > 0.5 and g < 0.3 and bl < 0.3:  # RAK4630 U.FL: gold plated
        b.inputs["Base Color"].default_value = (1.0, 0.71, 0.33, 1.0)
        b.inputs["Metallic"].default_value, b.inputs["Roughness"].default_value = 1.0, 0.25
    elif b.inputs["Metallic"].default_value == 1.0 and b.inputs["Roughness"].default_value == 1.0:
        metal = hi > 0.4 and (hi - lo < 0.25 * hi or (r > 0.6 and bl < 0.3 * r))
        b.inputs["Metallic"].default_value = 1.0 if metal else 0.0
        b.inputs["Roughness"].default_value = 0.3 if metal else 0.42
    elif b.inputs["Alpha"].default_value < 1.0 and g > r and g > bl:
        # Solder mask: a green filter over copper and laminate, glossy on top. Light through it twice tints the
        # copper below into lighter traces and pours, as on a real board. IOR 1: a thin film, no refraction.
        b.inputs["Base Color"].default_value = (0.04, 0.32, 0.09, 1.0)
        b.inputs["Alpha"].default_value = 1.0
        b.inputs["Transmission Weight"].default_value = 0.8  # some diffuse green: no halo round the modules
        b.inputs["IOR"].default_value = 1.0
        b.inputs["Roughness"].default_value = 0.0
        b.inputs["Coat Weight"].default_value = 1.0
        b.inputs["Coat Roughness"].default_value = 0.15
    elif m.name in board_mats and b.inputs["Metallic"].default_value == 1.0:
        # KiCad's board copper, exposed (yellow) or under the mask (grey): bare copper, as OSP leaves it (F-014).
        exposed = r > bl + 0.3
        b.inputs["Base Color"].default_value = (*COPPER, 1.0)
        b.inputs["Roughness"].default_value = 0.28 if exposed else 0.35
    elif m.name in board_mats and r > 0.3 and bl < r:  # FR4: darker, so the mask over bare laminate reads dark green
        b.inputs["Base Color"].default_value = (0.2, 0.19, 0.1, 1.0)

# --- Solder: a low tin pillow on every paste pad; under a part's terminals its edges show as fillets -----------
solder = principled("solder", (0.82, 0.82, 0.84), metallic=1.0, roughness=0.18)
bm = bmesh.new()
for p in job["paste"]:
    t = 0.00009  # 90 µm: a stencil's 120 µm of paste, reflowed
    verts = bmesh.ops.create_cube(bm, size=1.0)["verts"]
    bmesh.ops.scale(bm, vec=(p["w"] * 0.00094, p["h"] * 0.00094, t), verts=verts)
    bmesh.ops.rotate(bm, cent=(0, 0, 0), matrix=Matrix.Rotation(math.radians(p["angle"]), 3, "Z"), verts=verts)
    z = 0.0016 + t / 2 if p["top"] else -t / 2
    bmesh.ops.translate(bm, vec=(p["x"] / 1000, p["y"] / 1000, z), verts=verts)
solder_mesh = bpy.data.meshes.new("solder")
bm.to_mesh(solder_mesh)
bm.free()
solder_obj = bpy.data.objects.new("solder", solder_mesh)
scene.collection.objects.link(solder_obj)
solder_obj.data.materials.append(solder)
solder_obj.parent = pivot
bevel = solder_obj.modifiers.new("meniscus", "BEVEL")
bevel.offset_type, bevel.width_pct, bevel.segments = "PERCENT", 45, 4  # a domed top with rounded edges
solder_mesh.shade_smooth()
board.append(solder_obj)

# --- The enclosure ---------------------------------------------------------------------------------------------
parts = []
for p in job["parts"]:
    known = set(bpy.data.objects)
    bpy.ops.wm.stl_import(filepath=p["stl"], global_scale=0.001)
    (o,) = [x for x in bpy.data.objects if x not in known]
    o.data.materials.append(mats[p["material"]])
    bpy.context.view_layer.objects.active = o
    bpy.ops.object.shade_smooth_by_angle(angle=math.radians(35))  # fillets smooth, edges crisp
    parts.append((o, p["lid"]))

# --- Light, film, render ---------------------------------------------------------------------------------------
world = bpy.data.worlds.new("studio")
world.use_nodes = True
env = world.node_tree.nodes.new("ShaderNodeTexEnvironment")
env.image = bpy.data.images.load(job["hdri"])
bg = world.node_tree.nodes["Background"]
world.node_tree.links.new(env.outputs["Color"], bg.inputs["Color"])
scene.world = world

key = bpy.data.lights.new("key", "AREA")
key.size, key.energy = 0.25, 60.0
key_obj = bpy.data.objects.new("key", key)
scene.collection.objects.link(key_obj)

scene.render.engine = "CYCLES"
prefs = bpy.context.preferences.addons["cycles"].preferences
prefs.compute_device_type = "METAL"
prefs.get_devices()
for d in prefs.devices:
    d.use = d.type == "METAL"
print("cycles devices:", [(d.name, d.type, d.use) for d in prefs.devices])
scene.cycles.device = "GPU"
scene.cycles.samples = job.get("samples", 256)
scale = job.get("scale", 1.0)  # quick previews
scene.cycles.use_denoising = True
scene.cycles.max_bounces = scene.cycles.transmission_bounces = 16
scene.render.film_transparent = True
scene.render.image_settings.file_format = "PNG"
scene.render.image_settings.color_mode = "RGBA"
scene.view_settings.view_transform = "AgX"
for look in ("AgX - Punchy", "Punchy"):  # named differently across Blender versions
    try:
        scene.view_settings.look = look
        break
    except TypeError:
        pass

floor_mesh = bpy.data.meshes.new("floor")
floor_mesh.from_pydata([(-1, -1, 0), (1, -1, 0), (1, 1, 0), (-1, 1, 0)], [], [(0, 1, 2, 3)])
floor = bpy.data.objects.new("floor", floor_mesh)
floor.is_shadow_catcher = True
scene.collection.objects.link(floor)

cam_data = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cam_data)
scene.collection.objects.link(cam)
scene.camera = cam


def show(objs, visible):
    for o in objs:
        o.hide_render = not visible


def bounds(objs):
    pts = [o.matrix_world @ Vector(c) for o in objs if o.type == "MESH" and not o.hide_render for c in o.bound_box]
    lo = Vector([min(p[i] for p in pts) for i in range(3)])
    hi = Vector([max(p[i] for p in pts) for i in range(3)])
    return lo, hi


for view in job["views"]:
    enclosure = view["kind"] == "enclosure"
    # A dim HDRI and a high key light: its low softboxes would smear long shadows across the transparent floor.
    bg.inputs["Strength"].default_value = view.get("hdri", 0.35)
    pivot.location.z = job["board_z"] if enclosure else 0.0
    pivot.rotation_euler.y = math.pi if view.get("flip") else 0.0  # the bottom, mirrored as seen from below
    for o, lid in parts:
        o.location.z = view.get("explode", 0.0) if lid else 0.0
    show([o for o, _ in parts], enclosure)
    bpy.context.view_layer.update()
    lo, hi = bounds(board + [o for o, _ in parts])
    centre, radius = (lo + hi) / 2, (hi - lo).length / 2
    floor.hide_render = not view.get("floor", True)
    floor.location = (centre.x, centre.y, lo.z - 0.0002)
    floor.scale = (radius * 8, radius * 8, 1)

    w, h = view["size"]
    scene.render.resolution_x, scene.render.resolution_y = int(w * scale), int(h * scale)
    d = Vector(view["dir"]).normalized()
    if view.get("ortho"):
        cam_data.type = "ORTHO"
        cam_data.ortho_scale = max(hi.x - lo.x, hi.y - lo.y) * 1.08
        cam.location = centre + d * radius * 4
        cam.rotation_euler = (0.0, 0.0, 0.0)  # straight down, y up
    else:
        cam_data.type = "PERSP"
        cam_data.lens = 85.0
        vfov = 2 * math.atan(cam_data.sensor_width / 2 * min(w, h) / max(w, h) / cam_data.lens)
        cam.location = centre + d * radius / math.sin(vfov / 2) * 1.05
        cam.rotation_euler = (-d).to_track_quat("-Z", "Y").to_euler()
    cam_data.clip_start, cam_data.clip_end = radius / 100, radius * 100
    # Key light up and to the left of the camera, scaled to the subject.
    side = d.cross(Vector((0, 0, 1))).normalized() if abs(d.z) < 0.99 else Vector((1, 0, 0))
    dist = radius * 6
    key_obj.location = centre + (d * 0.6 + side * 0.5 + Vector((0, 0, 2.0))).normalized() * dist  # high: short shadows
    key_obj.rotation_euler = (centre - key_obj.location).to_track_quat("-Z", "Y").to_euler()
    key.size = radius * 2.5
    key.energy = (
        view.get("key", 3.5) * 2 * math.pi * dist**2
    )  # irradiance about `key` W/m², whatever the subject's size
    scene.render.filepath = view["out"]
    bpy.ops.render.render(write_still=True)
    print(f"rendered {view['out']}")
