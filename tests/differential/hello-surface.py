"""M06 host control only. Never pass stored pixels to an Android session."""
import argparse
import csv
import hashlib
from pathlib import Path
import runpy
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
LAB = ROOT / "target/differential/visual-probes"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--hold", type=int, default=0)
    hold = parser.parse_args().hold
    if not 0 <= hold <= 300:
        parser.error("invalid hold duration")
    with (ROOT / "tasks/evidencias/069-referencia.tsv").open() as stream:
        hello, = [row for row in csv.DictReader(stream, delimiter="\t") if row["step"] == "hello"]
    apk = LAB / "ref-m05-close4/hello.apk"
    image = LAB / "ref-m05-close5/hello.png"
    verify = runpy.run_path(str(HERE / "binder-domain.py"))["verify_fixture"]
    verify(apk, hello["apk_sha256"], ROOT / "tests/fixtures/visual-probes/build/hello-unsigned.apk",
           "0478909d244e25e850bb0c843f1a73f61f6f8440f3720fa3222ef2793330ad17",
           {"META-INF/VISUAL-P.EC", "META-INF/VISUAL-P.SF"})
    data = image.read_bytes()
    if hashlib.sha256(data).hexdigest() != hello["png_sha256"]:
        raise ValueError("unexpected reference frame")
    with tempfile.TemporaryDirectory() as directory:
        binary = Path(directory) / "hello"
        frame = Path(directory) / "reference.png"
        frame.write_bytes(data)
        subprocess.run(["xcrun", "swiftc", "-warnings-as-errors", "-parse-as-library",
                        ROOT / "src/platforms/macos/surface.swift",
                        ROOT / "tests/fixtures/graphics-buffer/hello.swift", "-o", binary], check=True)
        subprocess.run([binary, frame, str(hold)], check=True, timeout=12 + hold)


if __name__ == "__main__":
    main()
