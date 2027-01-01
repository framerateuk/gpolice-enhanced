"""Draws the two programs' icons (own artwork, nothing of the games): launcher/gpolice.png/.ico, overboard.png/.ico. Needs Pillow."""
import math, os
from PIL import Image, ImageDraw
os.chdir(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
S = 4
b = lambda *v: [x * S for x in v]


def sheet(top, low, line):
    im = Image.new("RGBA", (256 * S, 256 * S), (0, 0, 0, 0))
    ImageDraw.Draw(im).rounded_rectangle(b(8, 8, 248, 248), 36 * S, fill=top)
    other = Image.new("RGBA", im.size, (0, 0, 0, 0))
    ImageDraw.Draw(other).rounded_rectangle(b(8, 8, 248, 248), 36 * S, fill=low)
    part = other.crop(b(0, line, 256, 256))
    im.paste(part, b(0, line)[:2], part)
    return im, ImageDraw.Draw(im)


def save(im, name):
    im = im.resize((256, 256), Image.LANCZOS)
    im.save("launcher/%s.png" % name)
    im.save("launcher/%s.ico" % name, sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])


# a gunship over a city at night, seen from ahead
im, d = sheet((20, 30, 48), (14, 20, 32), 200)
for x, w, h in ((22, 26, 62), (52, 20, 96), (76, 30, 44), (150, 28, 52), (182, 22, 104), (208, 28, 70)):
    d.rectangle(b(x, 236 - h, x + w, 236), fill=(38, 56, 84))
    for wy in range(236 - h + 8, 230, 14):
        for wx in range(x + 5, x + w - 5, 9):
            d.rectangle(b(wx, wy, wx + 4, wy + 5), fill=(244, 176, 84) if (wx * 7 + wy * 3) % 5 < 2 else (62, 86, 120))
G, L, K = (128, 146, 168), (206, 218, 230), (60, 74, 94)
d.polygon(b(128, 88, 40, 104, 26, 122, 46, 128, 128, 122, 210, 128, 230, 122, 216, 104), fill=G)
for x in (44, 212):
    d.ellipse(b(x - 24, 92, x + 24, 140), fill=K)
    d.ellipse(b(x - 15, 101, x + 15, 131), fill=(240, 140, 50))
    d.ellipse(b(x - 8, 108, x + 8, 124), fill=(255, 220, 150))
d.polygon(b(128, 54, 98, 76, 92, 116, 108, 146, 128, 156, 148, 146, 164, 116, 158, 76), fill=L)
d.polygon(b(128, 66, 108, 82, 104, 106, 128, 114, 152, 106, 148, 82), fill=(34, 92, 138))
d.polygon(b(128, 66, 108, 82, 104, 106, 128, 114), fill=(84, 160, 206))
d.rectangle(b(104, 136, 112, 162), fill=K)
d.rectangle(b(144, 136, 152, 162), fill=K)
save(im, "gpolice")

# a pirate ship at sea
im, d = sheet((96, 176, 206), (24, 92, 124), 186)
d.ellipse(b(176, 30, 222, 76), fill=(250, 224, 140))
W, B, D = (246, 238, 214), (126, 74, 38), (84, 46, 24)
d.rectangle(b(122, 34, 129, 172), fill=D)
d.polygon(b(129, 28, 129, 54, 168, 41), fill=(28, 28, 34))
d.polygon(b(72, 62, 182, 62, 194, 104, 184, 150, 66, 150, 56, 104), fill=W)
d.polygon(b(126, 62, 182, 62, 194, 104, 184, 150, 126, 150), fill=(222, 208, 176))
d.ellipse(b(102, 80, 150, 122), fill=(40, 36, 40))
d.rectangle(b(114, 112, 138, 132), fill=(40, 36, 40))
for x in (114, 138):
    d.ellipse(b(x - 7, 93, x + 7, 108), fill=W)
for x in (120, 126, 132):
    d.line(b(x, 121, x, 131), fill=W, width=2 * S)
d.polygon(b(34, 158, 62, 170, 194, 170, 226, 148, 208, 212, 58, 212), fill=B)
d.line(b(46, 180, 216, 180), fill=(214, 160, 70), width=5 * S)
for x in (84, 126, 168):
    d.ellipse(b(x - 8, 188, x + 8, 204), fill=(30, 20, 16))
for i in range(6):
    d.pieslice(b(12 + i * 40, 200, 44 + i * 40, 232), 180, 360, fill=(60, 140, 170))
d.rectangle(b(20, 216, 236, 226), fill=(60, 140, 170))
save(im, "overboard")
