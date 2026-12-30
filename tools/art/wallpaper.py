"""wallpaper.py: the default wallpaper. blender -b --factory-startup -P wallpaper.py -- OUT.png WIDTH HEIGHT SAMPLES"""
import bpy, math, sys
from mathutils import Vector
out, w, h, samples = sys.argv[sys.argv.index("--")+1:][:4]
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene; sc.render.engine = "CYCLES"; c = sc.cycles
c.samples = int(samples); c.use_denoising = True; c.max_bounces = 8; c.use_adaptive_sampling = True
sc.render.resolution_x, sc.render.resolution_y = int(w), int(h); sc.render.filepath = out
sc.render.image_settings.file_format = "PNG"; sc.render.image_settings.color_depth = "16"
sc.view_settings.view_transform = "AgX"; sc.view_settings.look = "AgX - Medium High Contrast"
def lin(x): return tuple(((v/255+.055)/1.055)**2.4 if v/255 > .04045 else v/255/12.92 for v in bytes.fromhex(x)) + (1,)
def mat(name, col, rough, coat=0.0, metal=0.0, sheen=0.0):
    m = bpy.data.materials.new(name); m.use_nodes = True; b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = lin(col); b.inputs["Roughness"].default_value = rough
    b.inputs["Coat Weight"].default_value = coat; b.inputs["Coat Roughness"].default_value = .12; b.inputs["Metallic"].default_value = metal
    return m
def tube(pts, r, z, m, closed=False):
    cu = bpy.data.curves.new("t", "CURVE"); cu.dimensions = "3D"; cu.bevel_depth = r; cu.bevel_resolution = 24; cu.resolution_u = 48; cu.use_fill_caps = True
    s = cu.splines.new("BEZIER"); s.bezier_points.add(len(pts)-1)
    for p, (x, y, dz) in zip(s.bezier_points, pts): p.co = (x, y, z+dz); p.handle_left_type = p.handle_right_type = "AUTO"
    o = bpy.data.objects.new("t", cu); bpy.context.collection.objects.link(o); cu.materials.append(m)
    for q in (0, -1):                       # round ends
        bpy.ops.mesh.primitive_uv_sphere_add(segments=64, ring_count=32, radius=r, location=s.bezier_points[q].co); bpy.context.object.data.materials.append(m); bpy.ops.object.shade_smooth()
# long soft ribbons sweeping through the picture, one of them the heartbeat
cols = ["0B2F37", "0E444E", "115864", "17707E", "1CB0C4"]
n = 9
for i in range(n):
    t = i/(n-1); m = mat(f"m{i}", cols[min(4, int(t*4.2))], .46 - .1*t, coat=.22)
    pts = []
    for k in range(9):
        x = -13 + k*3.25
        y = -5.2 + i*1.32 + 1.9*math.sin(x*.27 + i*.34) + .5*math.sin(x*.6 - i*.5)
        pts.append((x, y, .9*math.sin(x*.32 + i*.8)))
    tube(pts, .78 - .02*i, -i*.28, m)
bpy.ops.mesh.primitive_plane_add(size=80, location=(0, 0, -5)); bpy.context.object.data.materials.append(mat("floor", "06161A", .6))
def area(loc, size, power, col, aim=(0, 0, 0)):
    l = bpy.data.lights.new("a", "AREA"); l.energy = power; l.size = size; l.color = lin(col)[:3]
    o = bpy.data.objects.new("a", l); bpy.context.collection.objects.link(o); o.location = loc; o.rotation_euler = (Vector(aim)-Vector(loc)).to_track_quat("-Z", "Y").to_euler()
area((-10, 9, 7), 9, 1500, "BFF4FF"); area((13, -6, 5), 6, 1900, "FF9A5C", (6, -1, 0)); area((2, 14, 4), 8, 500, "35D0E6")
wd = bpy.data.worlds.new("w"); sc.world = wd; wd.use_nodes = True; wd.node_tree.nodes["Background"].inputs[0].default_value = lin("123A46"); wd.node_tree.nodes["Background"].inputs[1].default_value = .9
cam = bpy.data.cameras.new("c"); cam.lens = 50; cam.dof.use_dof = True; cam.dof.focus_distance = 15.5; cam.dof.aperture_fstop = .7
o = bpy.data.objects.new("c", cam); bpy.context.collection.objects.link(o); o.location = (0, -5.5, 15); o.rotation_euler = (Vector((0, .2, 0))-o.location).to_track_quat("-Z", "Y").to_euler(); sc.camera = o
bpy.ops.render.render(write_still=True)
