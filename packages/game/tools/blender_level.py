"""Makes testing/level.glb and testing/hills.glb in the real Blender: a small level, laid out as a person would.

pip install bpy, then python3 tools/blender_level.py testing/level.glb testing/hills.glb in the package's folder.
"""
import bpy, math, sys
bpy.ops.wm.read_factory_settings(use_empty=True)
def mat(n,c,metal=0,rough=.7,glow=None):
    m=bpy.data.materials.new(n); m.use_nodes=True; b=m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value=(*c,1); b.inputs["Metallic"].default_value=metal; b.inputs["Roughness"].default_value=rough
    if glow: b.inputs["Emission Color"].default_value=(*glow,1); b.inputs["Emission Strength"].default_value=4
    return m
stone,wood,gold,red=mat("stone",(.4,.4,.42)),mat("wood",(.35,.18,.07)),mat("gold",(1,.7,.1),1,.25),mat("red",(.7,.05,.04),0,.4)
def put(n,m,op,**k):
    op(**k); o=bpy.context.object; o.name=n; o.data.materials.append(m); return o
cube=bpy.ops.mesh.primitive_cube_add
o=put("ground",stone,cube,size=1,location=(0,0,-.5)); o.scale=(40,40,1)
o=put("ramp",wood,cube,size=1,location=(0,8,1)); o.scale=(4,8,.3); o.rotation_euler=(math.radians(20),0,0)
o=put("platform",stone,cube,size=1,location=(0,14.6,1.25)); o.scale=(6,6,2.5)
for i in range(4):
    c=put("coin" if i==0 else "coin.%03d"%i,gold,bpy.ops.mesh.primitive_cylinder_add,vertices=16,radius=.4,depth=.1,location=(i*2-3,-4,1)); c.rotation_euler=(math.pi/2,0,0); c["worth"]=10*(i+1)
# copies that share one mesh, as Alt+D makes
a=put("crate",wood,cube,size=1,location=(4,2,.5)); a["weight"]=20
for i in range(3):
    b=a.copy(); b.name="crate.%03d"%(i+1); b.location=(4,2,1.5+i); bpy.context.collection.objects.link(b)
# an arch: one mesh with a hole you walk through
ring=put("arch",red,bpy.ops.mesh.primitive_torus_add,major_radius=3,minor_radius=.5,major_segments=16,minor_segments=6,location=(-8,2,0)); ring.rotation_euler=(math.pi/2,0,0)
e=bpy.data.objects.new("start",None); e.location=(0,-10,0); e.rotation_euler=(0,0,math.pi); bpy.context.collection.objects.link(e)
l=bpy.data.lights.new("lamp","POINT"); l.energy=400; l.color=(1,.6,.3); o=bpy.data.objects.new("lamp",l); o.location=(-8,2,2); bpy.context.collection.objects.link(o)
d=put("door",red,cube,size=1,location=(0,17,3.6)); d.scale=(1.4,.15,2.2)
# things that hang from an empty one, to keep the list tidy, one of them with a shape of its own under it
g=bpy.data.objects.new("park",None); g.location=(10,-4,0); bpy.context.collection.objects.link(g)
t=put("bench",wood,cube,size=1); t.parent=g; t.location=(1,0,.25); t.scale=(2,.6,.5)
h=put("lid",red,cube,size=1); h.parent=t; h.location=(0,0,.7); h.scale=(.5,.5,.4)
f=put("lift",stone,cube,size=1,location=(10,10,.15)); f.scale=(3,3,.3); f["held"]=True
s=put("sign",red,cube,size=1,location=(6,-8,1)); s.scale=(1,.1,1); s["solid"]=False
b=put("ball",gold,bpy.ops.mesh.primitive_uv_sphere_add,segments=12,ring_count=8,radius=.5,location=(8,4,2)); b["weight"]=5
bpy.ops.export_scene.gltf(filepath=sys.argv[1],export_format="GLB",export_extras=True,export_lights=True)

# and bumpy ground, for testing/hills.glb
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.mesh.primitive_grid_add(x_subdivisions=20,y_subdivisions=20,size=40); g=bpy.context.object; g.name="hills"
for v in g.data.vertices: v.co.z=2*math.sin(v.co.x/9)*math.cos(v.co.y/11)
bpy.ops.export_scene.gltf(filepath=sys.argv[2],export_format="GLB")
