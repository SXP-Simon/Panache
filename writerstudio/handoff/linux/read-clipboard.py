"""Check the isolated X11 clipboard using GTK in a different process."""
import ctypes as ct
import os
import sys
from pathlib import Path

root = Path(os.environ["PANACHE_GTK_CHECK"])
auth = Path(os.environ["XAUTHORITY"])
if auth.parent.parent != root / "tmp" or not auth.parent.name.startswith("xvfb-run."):
    raise SystemExit("Expected private Xvfb authentication")
if not os.environ["DISPLAY"].startswith(":") or not auth.is_file():
    raise SystemExit("Expected private Xvfb display")
expected = {
    "sentinel": "panache-test-marker",
    "saved": str(root / "output" / "Panache.wsproj"),
}[sys.argv[1]]
gtk = ct.CDLL("libgtk-3.so.0")
gtk.gtk_init_check.argtypes = (ct.c_void_p, ct.c_void_p)
gtk.gtk_init_check.restype = ct.c_int
if not gtk.gtk_init_check(None, None):
    raise SystemExit("Failed to initialize GTK")
gtk.gdk_atom_intern_static_string.argtypes = (ct.c_char_p,)
gtk.gdk_atom_intern_static_string.restype = ct.c_void_p
gtk.gtk_clipboard_get.argtypes = (ct.c_void_p,)
gtk.gtk_clipboard_get.restype = ct.c_void_p
gtk.gtk_clipboard_wait_for_text.argtypes = (ct.c_void_p,)
gtk.gtk_clipboard_wait_for_text.restype = ct.c_char_p
clipboard = gtk.gtk_clipboard_get(gtk.gdk_atom_intern_static_string(b"CLIPBOARD"))
if gtk.gtk_clipboard_wait_for_text(clipboard) != expected.encode():
    raise SystemExit("Different clipboard text")
