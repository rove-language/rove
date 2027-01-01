"""Makes the small models and the sound in testing/, for test_files.rv.

python3 tools/testing.py, in the package's folder. Nothing but Python's own library is needed.
"""
import json
import math
import struct
import zlib


def png(wide, high, dot):
    rows = b"".join(b"\0" + b"".join(bytes(dot(x, y)) for x in range(wide)) for y in range(high))
    piece = lambda name, data: struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))
    return b"\x89PNG\r\n\x1a\n" + piece(b"IHDR", struct.pack(">IIBBBBB", wide, high, 8, 6, 0, 0, 0)) + piece(b"IDAT", zlib.compress(rows, 9)) + piece(b"IEND", b"")


class Glb:
    def __init__(self):
        self.data = b""
        self.views, self.lists = [], []

    def view(self, data):
        self.data += b"\0" * (-len(self.data) % 4)
        self.views.append({"buffer": 0, "byteOffset": len(self.data), "byteLength": len(data)})
        self.data += data
        return len(self.views) - 1

    def add(self, rows, kind="f", whole=False):
        rows = [r if isinstance(r, (list, tuple)) else [r] for r in rows]
        wide = len(rows[0])
        names = {1: "SCALAR", 2: "VEC2", 3: "VEC3", 4: "VEC4", 16: "MAT4"}
        codes = {"f": 5126, "H": 5123, "B": 5121}
        view = self.view(b"".join(struct.pack("<%d%s" % (wide, kind), *r) for r in rows))
        made = {"bufferView": view, "componentType": codes[kind], "count": len(rows), "type": names[wide]}
        if whole:
            made["normalized"] = True
        self.lists.append(made)
        return len(self.lists) - 1

    def save(self, path, about):
        about.update({"asset": {"version": "2.0"}, "scene": 0, "buffers": [{"byteLength": len(self.data)}], "bufferViews": self.views, "accessors": self.lists})
        words = json.dumps(about, separators=(",", ":")).encode()
        words += b" " * (-len(words) % 4)
        data = self.data + b"\0" * (-len(self.data) % 4)
        whole = struct.pack("<III", 0x46546C67, 2, 28 + len(words) + len(data)) + struct.pack("<II", len(words), 0x4E4F534A) + words + struct.pack("<II", len(data), 0x004E4942) + data
        open(path, "wb").write(whole)
        return whole


def box(x0, y0, z0, x1, y1, z1):
    """Corners, normals, places in the picture and triangles of a box."""
    at, way, spot, order = [], [], [], []
    low, high = (x0, y0, z0), (x1, y1, z1)
    for axis in range(3):
        for side in (0, 1):
            a, b, first = (axis + 1) % 3, (axis + 2) % 3, len(at)
            for u, v in ((0, 0), (1, 0), (1, 1), (0, 1)):
                p = [0, 0, 0]
                p[axis] = (low, high)[side][axis]
                p[a], p[b] = (low, high)[u][a], (low, high)[v][b]
                at.append(p)
                n = [0, 0, 0]
                n[axis] = side * 2 - 1
                way.append(n)
                spot.append([u, v])
            order += [first, first + 1, first + 2, first, first + 2, first + 3]
    return at, way, spot, order


def turn_x(a):
    return [math.sin(a / 2), 0, 0, math.cos(a / 2)]


# A walker: a body and two legs, each leg on a bone, 200 units high. It stands, walks and runs, and can bow.
g = Glb()
at, way, spot, order, bones, pulls = [], [], [], [], [], []
for bone, sides in ((0, (-40, 100, -20, 40, 200, 20)), (1, (-35, 0, -12, -5, 100, 12)), (2, (5, 0, -12, 35, 100, 12))):
    a, w, s, o = box(*sides)
    order += [i + len(at) for i in o]
    at, way, spot = at + a, way + w, spot + s
    bones += [[bone, 0, 0, 0]] * len(a)
    pulls += [[255, 0, 0, 0]] * len(a)
places = [[0, 100, 0], [-20, 0, 0], [20, 0, 0]]
back = lambda x, y, z: [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, -x, -y, -z, 1]
shape = {"attributes": {"POSITION": g.add(at), "NORMAL": g.add(way), "TEXCOORD_0": g.add(spot), "JOINTS_0": g.add(bones, "B"), "WEIGHTS_0": g.add(pulls, "B", True)}, "indices": g.add(order, "H"), "material": 0}
skin = {"joints": [1, 2, 3], "inverseBindMatrices": g.add([back(0, 100, 0), back(-20, 100, 0), back(20, 100, 0)])}


def clip(name, seconds, far, bow=0):
    times = g.add([seconds * i / 4 for i in range(5)])
    tracks = []
    for bone, side in ((2, 1), (3, -1)):
        tracks.append((bone, g.add([turn_x(side * far * math.sin(math.pi * i / 2)) for i in range(5)])))
    tracks.append((1, g.add([turn_x(bow * math.sin(math.pi * i / 4)) for i in range(5)])))
    return {"name": name, "samplers": [{"input": times, "output": t[1]} for t in tracks], "channels": [{"sampler": i, "target": {"node": t[0], "path": "rotation"}} for i, t in enumerate(tracks)]}


clips = [clip("Rig|Idle", 2, 0.02), clip("Rig|Walk", 1, 0.5), clip("Rig|Run", 0.6, 0.9), clip("Rig|Bow", 1, 0, 1.2)]
picture = g.view(png(16, 16, lambda x, y: (214, 120, 60, 255) if (x // 4 + y // 4) % 2 else (240, 220, 180, 255)))
walker = g.save("testing/walker.glb", {
    "scenes": [{"nodes": [0]}], "skins": [skin], "animations": clips, "meshes": [{"primitives": [shape]}],
    "nodes": [{"children": [1, 4]}, {"children": [2, 3], "translation": places[0]}, {"translation": places[1]}, {"translation": places[2]}, {"mesh": 0, "skin": 0}],
    "materials": [{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicFactor": 0, "roughnessFactor": 0.7}}],
    "textures": [{"source": 0}], "images": [{"bufferView": picture, "mimeType": "image/png"}],
})

# A gate: two posts and a bar, in three parts. One is placed by a matrix, one is painted corner by corner and has
# no normals, and the bar glows.
g = Glb()
at, way, spot, order = box(-0.25, 0, -0.25, 0.25, 3, 0.25)
post = {"attributes": {"POSITION": g.add(at), "NORMAL": g.add(way)}, "indices": g.add(order, "B"), "material": 0}
painted = {"attributes": {"POSITION": g.add(at), "COLOR_0": g.add([[255, 128, 0, 255]] * len(at), "B", True)}, "indices": post["indices"]}
at, way, spot, order = box(-2.25, 3, -0.25, 2.25, 3.5, 0.25)
bar = {"attributes": {"POSITION": g.add([at[i] for i in order]), "NORMAL": g.add([way[i] for i in order])}, "material": 1}
g.save("testing/gate.glb", {
    "scenes": [{"nodes": [0, 1, 2]}], "meshes": [{"primitives": [post]}, {"primitives": [painted]}, {"primitives": [bar]}],
    "nodes": [{"mesh": 0, "matrix": [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, -2, 0, 0, 1]}, {"mesh": 1, "translation": [2, 0, 0], "scale": [1, 1, 1]}, {"mesh": 2}],
    "materials": [{"pbrMetallicRoughness": {"baseColorFactor": [0.2, 0.2, 0.25, 1]}}, {"emissiveFactor": [0, 1, 0.5]}],
})

open("testing/cut.glb", "wb").write(walker[:len(walker) // 2])

# A short knock.
rate = 8000
knock = [int(20000 * math.exp(-i / 200) * math.sin(i * 0.35)) for i in range(1200)]
data = struct.pack("<%dh" % len(knock), *knock)
open("testing/knock.wav", "wb").write(b"RIFF" + struct.pack("<I", 36 + len(data)) + b"WAVEfmt " + struct.pack("<IHHIIHH", 16, 1, 1, rate, rate * 2, 2, 16) + b"data" + struct.pack("<I", len(data)) + data)
