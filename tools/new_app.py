"""Copy a template to a new folder: new_app.py TEMPLATE FOLDER"""
import re
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def main():
    templates = sorted(p.parent.name for p in ROOT.glob("templates/*/Cargo.toml"))
    if len(sys.argv) != 3 or sys.argv[1] not in templates:
        sys.exit(f"{__doc__}\nTemplates: {', '.join(templates)}")
    source, target = ROOT / "templates" / sys.argv[1], Path(sys.argv[2]).resolve()
    if target.exists():
        sys.exit(f"{target} exists already")
    if ROOT in target.parents:
        sys.exit("Choose a folder outside of this repository")
    name = re.sub(r"[^a-z0-9_-]+", "-", target.name.lower()).strip("-_")
    if not name or name[0].isdigit():
        sys.exit("The name of the folder has to begin with a letter")
    shutil.copytree(source, target, ignore=shutil.ignore_patterns("target"))
    manifest = target / "Cargo.toml"
    text = manifest.read_text(encoding="utf8")
    text = text.replace(f"nativyra-template-{source.name}", name)
    text = text.replace("../../crates/desktop", (ROOT / "crates/desktop").as_posix())
    text = text.replace('license = "Apache-2.0"\n', "")
    # The patch that the workspace applies does not reach other workspaces.
    patch = (ROOT / "third_party/zbus").as_posix()
    text += f'\n# As in the workspace of Nativyra, for a fixed security problem.\n[patch.crates-io]\nzbus = {{ path = "{patch}" }}\n'
    manifest.write_text(text, encoding="utf8", newline="\n")
    print(f"Created {target}\nStart it there with: cargo run")


if __name__ == "__main__":
    main()
