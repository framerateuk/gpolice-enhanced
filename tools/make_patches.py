"""Writes launcher/src/patches.rs: what is changed in the players' copies of the two programs.

    python tools/make_patches.py <GPOLICE.EXE> <OB.EXE>        (the discs' own; nothing of them goes into the result but what is replaced)
The changes are those of tools/*/patch_exe.py (new code in caves.s), and the ones listed here.
"""
import contextlib, importlib.util, io, os, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
# file offset, old bytes, new bytes
MORE = {
    "gpolice": [
        # Proton takes Wine's own ddraw.dll before one beside the game: ours has another name.
        (0xf73cb, b"DDRAW.dll\0", b"gpenh.dll\0"),
        # No speed test at the first start (43cbb8): at 60 pictures a second it always lowered the view depth.
        (0x43cbb8 - 0x400c00, b"\x53\x51\x52", b"\xc3\x51\x52"),
    ],
    "overboard": [(0xafb45, b"DDRAW.dll\0", b"obenh.dll\0")],
}

out = ['//! Changes to the player\'s copies of the two programs: place in the file, new bytes. Made by tools/make_patches.py, which says what they are.',
       "", "pub type Patches = &'static [(usize, &'static [u8])];"]
for name, path in zip(("gpolice", "overboard"), sys.argv[1:3], strict=True):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, name, "patch_exe.py"))
    kit = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(kit)
    old = open(path, "rb").read()
    with tempfile.TemporaryDirectory() as t, contextlib.redirect_stdout(io.StringIO()):
        kit.main(path, os.path.join(t, "x"))
        new = bytearray(open(os.path.join(t, "x"), "rb").read())
    for at, was, now in MORE[name]:
        assert new[at:at + len(was)] == was and len(was) == len(now), (name, hex(at), bytes(new[at:at + len(was)]))
        new[at:at + len(now)] = now
    base = old + bytes(len(new) - len(old))
    runs, i = [], 0
    while i < len(new):
        if base[i] == new[i]:
            i += 1
            continue
        j = i
        while j < len(new) and any(base[k] != new[k] for k in range(j, min(j + 8, len(new)))):
            j += 1
        runs.append((i, bytes(new[i:j])))
        i = j
    out += ["", "/// The file's new length.", "pub const %s_LENGTH: usize = %#x;" % (name.upper(), len(new)), "pub const %s: Patches = &[" % name.upper()]
    for at, b in runs:
        out.append("    (%#x, &[%s])," % (at, ", ".join("0x%02x" % v for v in b)))
    out.append("];")
open(os.path.join(HERE, "..", "launcher", "src", "patches.rs"), "w", newline="\n").write("\n".join(out) + "\n")
