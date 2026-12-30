"""Prepare the Stream Tube checkout or package the Windows GUI installer."""
import argparse
import gzip
import hashlib
import os
import shutil
import struct
import subprocess
import tempfile
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZIP_STORED, ZipFile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
UPSTREAM = "7659f82c0049508d3b0b163b58c862e2bb99acc2"
STOCK = "StreamTube-1.2.5-windows-x64.zip"
STOCK_SHA = "a0736e01e74e984ce26e22fe26421f07408b7829316b5f17a1a9cdc8699f7e10"
NODE = "node-v24.24.0-win-x64"
NODE_SHA = "97cde0e6f2bfc44422cdb37ea507ca06f257b8bd70852ee532d44684e46561fc"
OUTPUT = "Install-StreamTube-VOT-Windows-x64.zip"
EXE = "Install-StreamTube-VOT.exe"
SOURCES = (
    "src/player/vot.rs", "src/player/vot_login.rs",
    "src/i18n/locales/vot-ru.json",
    "tools/vot/.gitignore", "tools/vot/package.json",
    "tools/vot/package-lock.json", "tools/vot/bridge.mjs", "tools/vot/languages.test.mjs",
    "tools/vot/upload.mjs", "tools/vot/upload.test.mjs",
)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def verified_zip(path, expected):
    if sha(path.read_bytes()) != expected:
        raise ValueError(f"SHA-256 mismatch for {path.name}")
    return ZipFile(path)


def check_gui(data):
    offset, = struct.unpack_from("<I", data, 60)
    if (data[:2] != b"MZ" or data[offset:offset+6] != b"PE\0\0\x64\x86"
            or struct.unpack_from("<H", data, offset + 92)[0] != 2):
        raise ValueError("Expected a Windows x64 GUI executable")


def prepare(source):
    git = ["git", "-C", str(source)]
    if subprocess.check_output(git + ["rev-parse", "HEAD"], text=True).strip() != UPSTREAM:
        raise ValueError("Expected Stream Tube Desktop v1.2.5")
    if subprocess.check_output(git + ["status", "--porcelain"]):
        raise ValueError("Prepare requires a clean checkout")
    for name in SOURCES:
        if (source / name).exists() or not (ROOT / "streamtube" / name).is_file():
            raise ValueError(f"Unexpected source or destination for {name}")
    patch = str(ROOT / "streamtube-1.2.5.patch")
    subprocess.run(git + ["apply", "--check", patch], check=True)
    subprocess.run(git + ["apply", patch], check=True)
    for name in SOURCES:
        destination = source / name
        destination.parent.mkdir(exist_ok=True, parents=True)
        shutil.copyfile(ROOT / "streamtube" / name, destination)
    print("Prepared", source)


def package(source, app_path, downloads, out):
    app = app_path.read_bytes()
    check_gui(app)
    bridge = (source / "tools/vot/dist/streamtube-vot.mjs").read_bytes()
    if not bridge or bridge not in app:
        raise ValueError("Rebuild the player with STREAMTUBE_EMBED_VOT=1")
    with verified_zip(downloads / STOCK, STOCK_SHA) as stock:
        original = stock.read("streamtube.exe")
    with verified_zip(downloads / (NODE + ".zip"), NODE_SHA) as runtime:
        node = runtime.read(NODE + "/node.exe")
        notice = runtime.read(NODE + "/LICENSE")
    compiler = Path(os.environ["SystemRoot"]) / "Microsoft.NET/Framework64/v4.0.30319/csc.exe"
    out.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=out) as folder:
        stage = Path(folder)
        for name, data in [("streamtube.gz", app), ("node.gz", node)]:
            with gzip.open(stage / name, "wb", compresslevel=5) as f:
                f.write(data)
        (stage / "PayloadInfo.cs").write_text(
            "internal static class PayloadInfo {\n"
            f'internal const string OriginalHash = "{sha(original)}";\n'
            f'internal const string AppHash = "{sha(app)}";\n'
            f'internal const string NodeHash = "{sha(node)}";\n'
            "}\n", encoding="utf-8"
        )
        subprocess.run([
            str(compiler), "/nologo", "/target:winexe", "/platform:x64", "/optimize+",
            "/reference:System.Windows.Forms.dll", "/codepage:65001",
            f"/win32icon:{ROOT / 'assets/streamtube-vot.ico'}", f"/out:{EXE}",
            "/resource:streamtube.gz,streamtube.gz", "/resource:node.gz,node.gz",
            str(HERE / "VotSetup.cs"), "PayloadInfo.cs",
        ], check=True, cwd=stage)
        check_gui((stage / EXE).read_bytes())
        with ZipFile(stage / OUTPUT, "w", ZIP_DEFLATED, compresslevel=5) as z:
            z.write(stage / EXE, EXE, compress_type=ZIP_STORED)
            z.write(HERE / "Readme.ru.txt", "Инструкция.txt")
            z.writestr("licenses/Node.js.txt", notice)
            for name in ("StreamTube", "vot.js", "voice-over-translation", "mpv", "protobuf-es", "undici"):
                z.write(ROOT / "licenses" / (name + ".txt"), f"licenses/{name}.txt")
        with ZipFile(stage / OUTPUT) as z:
            if z.testzip() is not None:
                raise ValueError("ZIP verification failed")
        (stage / OUTPUT).replace(out / OUTPUT)
    print(sha((out / OUTPUT).read_bytes()), out / OUTPUT)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("step", choices=("prepare", "package"))
    parser.add_argument("--source", type=Path, default=ROOT / "upstream")
    parser.add_argument("--downloads", type=Path, default=ROOT / "downloads")
    parser.add_argument("--app", type=Path, help="Override the player binary to package")
    parser.add_argument("--out", type=Path, default=ROOT / "dist")
    args = parser.parse_args()
    source = args.source.resolve()
    if args.step == "prepare":
        prepare(source)
    else:
        app = args.app or source / "target/debug/streamtube.exe"
        package(source, app, args.downloads, args.out.resolve())


if __name__ == "__main__":
    main()
