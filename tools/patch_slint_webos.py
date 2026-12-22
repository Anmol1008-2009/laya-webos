"""Patch slint-webos src/surface.rs in Cargo's registry cache for LG webOS 4.x GLES 2.0 compatibility.

LG webOS 4.4.3 (goldilocks-gorongosa) rejects EGL_OPENGL_ES3_BIT with EGL_BAD_ATTRIBUTE.
Switching the requested context to OpenGL ES 2.0 with a 16-bit depth buffer works across
webOS 4.x through webOS 23 with FemtoVG.
"""

import pathlib
import sys

cargo_home = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else pathlib.Path("/usr/local/cargo")
matches = list(cargo_home.glob("registry/src/*/slint-webos-*/src/surface.rs"))
if not matches:
    raise SystemExit(f"slint-webos surface.rs not found under {cargo_home}/registry/src")

for path in matches:
    src = path.read_text()
    updated = src.replace(
        "attributes.set_context_version(3, 0);",
        "attributes.set_context_version(2, 0);",
    ).replace(
        "attributes.set_depth_size(24);",
        "attributes.set_depth_size(16);",
    )
    if updated == src:
        print(f"already patched or unchanged: {path}")
    else:
        path.write_text(updated)
        print(f"patched for GLES 2.0: {path}")
