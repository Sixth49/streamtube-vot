"""Exercise a locally built release in an isolated copy of Stream Tube on Windows."""
import argparse
import os
import struct
import subprocess
import tempfile
import unittest
from pathlib import Path
from zipfile import ZipFile

from build import EXE, NODE, NODE_SHA, OUTPUT, ROOT, STOCK, STOCK_SHA, check_gui, sha, verified_zip


class InstallerTest(unittest.TestCase):
    def test_setup(self):
        scratch = tempfile.TemporaryDirectory(dir=options.archive.resolve().parent)
        self.addCleanup(scratch.cleanup)
        base = Path(scratch.name)
        setup = base / EXE
        folder = base / "Local" / "Programs" / "Stream Tube"
        folder.mkdir(parents=True)
        player = folder / "streamtube.exe"
        node = folder / "node.exe"
        with ZipFile(options.archive) as z:
            self.assertIsNone(z.testzip())
            executable = z.read(EXE)
            check_gui(executable)
            icon = (ROOT / "assets/streamtube-vot.ico").read_bytes()
            count, = struct.unpack_from("<H", icon, 4)
            self.assertEqual(count, 10)
            for index in range(count):
                length, offset = struct.unpack_from("<II", icon, 14 + index * 16)
                self.assertGreater(length, 0)
                self.assertTrue(icon[offset:offset + length] in executable, "Missing icon frame")
            z.extract(EXE, base)
        with verified_zip(options.downloads / STOCK, STOCK_SHA) as stock:
            stock.extract(player.name, folder)
            stock.extract("libmpv-2.dll", folder)
        with verified_zip(options.downloads / (NODE + ".zip"), NODE_SHA) as runtime:
            node_hash = sha(runtime.read(NODE + "/node.exe"))
        original = sha(player.read_bytes())
        expected = sha(options.app.read_bytes())

        def detect():
            return subprocess.check_output([
                "powershell.exe", "-NoProfile", "-NonInteractive", "-Command",
                "$ErrorActionPreference = 'Stop'; "
                "$asm = [Reflection.Assembly]::LoadFile((Resolve-Path './" + EXE + "').Path); "
                "$flags = [Reflection.BindingFlags]'Static,NonPublic'; "
                "$find = $asm.GetType('VotSetup').GetMethod('FindCandidate', $flags); "
                "$here = (Get-Location).Path; "
                "$path = $find.Invoke($null, [string[]]@($here, (Join-Path $here 'Local'))); "
                "if (!$path) { 'none' } elseif ((Split-Path $path) -eq $here) { 'portable' } "
                "elseif ($path -eq (Join-Path $here 'Local/Programs/Stream Tube/streamtube.exe')) "
                "{ 'standard' } else { 'unexpected' }"
            ], cwd=base, creationflags=subprocess.CREATE_NO_WINDOW, timeout=30).strip()

        def install(status):
            result = subprocess.run([str(setup), "--test-install", str(player)], timeout=45)
            self.assertEqual(result.returncode, status)

        self.assertEqual(detect(), b"standard")
        (base / "streamtube.exe").write_bytes(player.read_bytes())
        self.assertEqual(detect(), b"standard")  # sibling still lacks libmpv
        (base / "libmpv-2.dll").touch()
        self.assertEqual(detect(), b"portable")
        (base / "streamtube.exe").write_bytes(b"unsupported")
        self.assertEqual(detect(), b"standard")
        node.write_bytes(b"do not replace")
        install(1)
        self.assertEqual(node.read_bytes(), b"do not replace")
        self.assertEqual(sha(player.read_bytes()), original)
        node.unlink()
        install(0)
        self.assertEqual(sha(player.read_bytes()), expected)
        check_gui(player.read_bytes())
        backups = list(folder.glob("streamtube.exe.pre-vot-*.bak"))
        self.assertEqual(len(backups), 1)
        self.assertEqual(sha(backups[0].read_bytes()), original)
        self.assertEqual(sha(node.read_bytes()), node_hash)
        self.assertEqual(subprocess.check_output(
            [str(node), "--version"], env=dict(os.environ, PATH=""),
            creationflags=subprocess.CREATE_NO_WINDOW, timeout=15
        ).strip(), b"v24.24.0")
        self.assertEqual(detect(), b"standard")
        install(0)
        self.assertEqual(list(folder.glob("streamtube.exe.pre-vot-*.bak")), backups)
        if options.previous:
            previous = options.previous.read_bytes()
            player.write_bytes(previous)
            self.assertEqual(detect(), b"standard")
            install(0)
            self.assertEqual(sha(player.read_bytes()), expected)
            saved = set(folder.glob("streamtube.exe.pre-vot-*.bak")) - set(backups)
            self.assertEqual(len(saved), 1)
            self.assertEqual(saved.pop().read_bytes(), previous)
        player.write_bytes(b"unsupported")
        self.assertEqual(detect(), b"none")
        install(1)
        self.assertEqual(player.read_bytes(), b"unsupported")
        self.assertEqual(sha(backups[0].read_bytes()), original)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--downloads", type=Path, default=ROOT / "downloads")
    parser.add_argument("--archive", type=Path, default=ROOT / "dist" / OUTPUT)
    parser.add_argument("--previous", type=Path, help="Also test updating a v1.0.0 or v1.1.0 player")
    parser.add_argument("--app", type=Path, default=ROOT / "upstream/target/debug/streamtube.exe")
    options = parser.parse_args()
    unittest.main(argv=["test_setup"], verbosity=2)
