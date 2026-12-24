"""Give the Windows app its icon, version details, and manifest. Rust has no resource compiler of its own.

    python tools/stamp.py dist/windows/HeyKeys.exe
"""

import ctypes
from ctypes import wintypes
from pathlib import Path
import re
import struct
import sys

import icon

ROOT = Path(__file__).resolve().parent.parent
ICON, GROUP_ICON, VERSION, MANIFEST = 3, 14, 16, 24
LANGUAGE = 0x0409

MANIFEST_TEXT = b"""<?xml version="1.0" encoding="utf-8"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
    <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
  </requestedPrivileges></security></trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
    <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
  </application></compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
    <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
  </windowsSettings></application>
  <dependency><dependentAssembly>
    <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
  </dependentAssembly></dependency>
</assembly>
"""


def block(name, value=b"", kind=1, children=()):
    """One node of a version resource: a header, a name, a value, and more nodes, each starting on a multiple of 4."""
    pad = lambda data: data + b"\0" * (-len(data) % 4)
    count = len(value) // 2 if kind else len(value)
    body = pad(b"\0" * 6 + (name + "\0").encode("utf-16-le")) + value
    for child in children:
        body = pad(body) + child
    return struct.pack("<HHH", len(body), count, kind) + body[6:]


def version_info(version):
    major, minor, patch = (int(part) for part in version.split("."))
    high, low = major << 16 | minor, patch << 16
    fixed = struct.pack("<13I", 0xFEEF04BD, 0x10000, high, low, high, low, 0x3F, 0, 0x40004, 1, 0, 0, 0)
    strings = {"FileDescription": "HeyKeys", "FileVersion": version, "ProductName": "HeyKeys", "ProductVersion": version,
               "OriginalFilename": "HeyKeys.exe", "LegalCopyright": "MIT License"}
    table = block("040904b0", children=[block(name, (text + "\0").encode("utf-16-le")) for name, text in strings.items()])
    return block("VS_VERSION_INFO", fixed, 0, [
        block("StringFileInfo", children=[table]),
        block("VarFileInfo", children=[block("Translation", struct.pack("<HH", LANGUAGE, 1200), 0)]),
    ])


def resources(version):
    data = icon.ico()
    count = struct.unpack_from("<H", data, 4)[0]
    group = bytearray(data[:6])
    for at in range(count):
        entry = data[6 + 16 * at:22 + 16 * at]
        size, offset = struct.unpack_from("<II", entry, 8)
        yield ICON, at + 1, bytes(data[offset:offset + size])
        group += entry[:12] + struct.pack("<H", at + 1)
    yield GROUP_ICON, 1, bytes(group)
    yield VERSION, 1, version_info(version)
    yield MANIFEST, 1, MANIFEST_TEXT


def main():
    version = re.search(r'^version = "(\d+\.\d+\.\d+)"', (ROOT / "app" / "Cargo.toml").read_text(encoding="utf-8"), re.M)[1]
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.BeginUpdateResourceW.restype = wintypes.HANDLE
    kernel.UpdateResourceW.argtypes = [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_void_p, wintypes.WORD, ctypes.c_char_p, wintypes.DWORD]
    kernel.EndUpdateResourceW.argtypes = [wintypes.HANDLE, wintypes.BOOL]

    def check(result):
        if not result:
            raise ctypes.WinError(ctypes.get_last_error())
        return result

    update = check(kernel.BeginUpdateResourceW(sys.argv[1], False))
    for kind, name, data in resources(version):
        check(kernel.UpdateResourceW(update, kind, name, LANGUAGE, data, len(data)))
    check(kernel.EndUpdateResourceW(update, False))


if __name__ == "__main__":
    main()
