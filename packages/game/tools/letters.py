# Makes letters.h from Roboto Bold (Apache License 2.0): each letter as a
# small picture of how far each dot is from the letter's edge, which stays
# sharp at any size. Usage: python3 letters.py Roboto-Bold.ttf letters.h
import sys, base64
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import distance_transform_edt as edt
SIZE, UP, PAD, WIDE = 30, 8, 4, 512
want = [chr(c) for c in range(32, 127)] + [chr(c) for c in range(0xA1, 0x100) if c != 0xAD] + list("–—‘’“”•…€₹√×÷")
# Shapes that games want and the font doesn't have: [[points]] in a square of 24.
SHAPES = {"♥": "12,22 2,12 1,7 3,3.5 7,2.5 10,4 12,7 14,4 17,2.5 21,3.5 23,7 22,12", "★": "12,1 15.2,8.6 23.4,9.2 17.1,14.5 19.1,22.5 12,18.2 4.9,22.5 6.9,14.5 0.6,9.2 8.8,8.6"}
font = ImageFont.truetype(sys.argv[1], SIZE * UP)
blank = font.getmask("\uffff").getbbox()
rows, table, x, y, high = [], [], 0, 0, 0
page = np.zeros((1024, WIDE), np.uint8)
for ch in dict.fromkeys(want):
    left, top, right, bottom = font.getbbox(ch, anchor="ls")
    w, h = max(1, -(-(right - left) // UP)) + PAD * 2, max(1, -(-(bottom - top) // UP)) + PAD * 2
    if ch == " ": w = h = 1
    big = Image.new("L", (w * UP, h * UP)); ImageDraw.Draw(big).text((PAD * UP - left, PAD * UP - top), ch, 255, font, anchor="ls")
    a = np.array(big) > 127
    d = (edt(a) - edt(~a)) / UP if a.any() else np.full(a.shape, -99.)
    s = d.reshape(h, UP, w, UP).mean((1, 3))
    v = np.clip(np.round((s / PAD * .5 + .5) * 15), 0, 15).astype(np.uint8)
    if x + w > WIDE: x, y, high = 0, y + high, 0
    page[y:y + h, x:x + w] = v
    table.append((ord(ch), x, y, w, h, left / UP - PAD, top / UP - PAD, font.getlength(ch) / UP))
    x += w; high = max(high, h)
for ch, shape in SHAPES.items():
    w = h = 24 + PAD * 2
    big = Image.new("L", (w * UP, h * UP)); ImageDraw.Draw(big).polygon([((float(p.split(",")[0]) + PAD) * UP, (float(p.split(",")[1]) + PAD) * UP) for p in shape.split()], 255)
    a = np.array(big) > 127
    s = ((edt(a) - edt(~a)) / UP).reshape(h, UP, w, UP).mean((1, 3))
    if x + w > WIDE: x, y, high = 0, y + high, 0
    page[y:y + h, x:x + w] = np.clip(np.round((s / PAD * .5 + .5) * 15), 0, 15).astype(np.uint8)
    table.append((ord(ch), x, y, w, h, -PAD + 1, -23 - PAD, 26))
    x += w; high = max(high, h)
table.append((0xFE0F, 0, 0, 1, 1, 0, 0, 0)) # "as a picture", which comes after an emoji: nothing to see
tall = -(-(y + high) // 4) * 4
page = page[:tall]
data = base64.b64encode((page[:, ::2] << 4 | page[:, 1::2]).tobytes()).decode()
with open(sys.argv[2], "w") as f:
    f.write("/* Made by tools/letters.py from Roboto Bold, Copyright Google, Apache License 2.0. */\n")
    f.write(f"enum {{ RG_LETTERS_W = {WIDE}, RG_LETTERS_H = {tall}, RG_LETTERS_SIZE = {SIZE}, RG_LETTERS_N = {len(table)} }};\n")
    f.write("static const float rg_letters[][8] = {" + ",".join("{%d,%d,%d,%d,%d,%.2f,%.2f,%.2f}" % t for t in table) + "};\n")
    f.write("static const char *const rg_letters_data[] = {\n" + ",\n".join('"%s"' % data[i:i + 2000] for i in range(0, len(data), 2000)) + ",\n0};\n")
print(tall, len(table), len(data))
