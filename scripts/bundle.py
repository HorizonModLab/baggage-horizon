"""Verify the assembled .hmod against the source tree, then package the Windows install."""
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED
import json
import hashlib
import tomllib

root = Path(__file__).resolve().parents[1]
manifest = tomllib.loads((root / "horizon-mod.toml").read_text())
package = tomllib.loads((root / "Cargo.toml").read_text())
assert package["package"]["version"] == manifest["version"]
out = root / "target/horizon-mod"
key = manifest["id"]
mod = out / (key + ".hmod")
dest = out / f'{manifest["name"].replace(" ", "-")}-{manifest["version"]}-Windows.zip'
with ZipFile(mod) as z:
    assert z.testzip() is None
    uses = json.loads(z.read("uses.json"))
    assert uses["schema"] == 1 and uses["made_for"] == manifest["native"]["horizon"]
    assert uses["entries"] and all(e["hash"] for e in uses["entries"])
    assert len({e["id"] for e in uses["entries"]}) == len(uses["entries"])
    files = {"Cargo.toml", "horizon-mod.toml", "uses.json"}
    files.update({"README.md", "README.en.md"})
    for folder in ["src", "data", "assets"]:
        files.update(p.relative_to(root).as_posix() for p in (root / folder).rglob("*") if p.is_file())
    if "Cargo.lock" in z.namelist():
        files.add("Cargo.lock")
    assert len(z.namelist()) == len(files) and files == set(z.namelist()), files ^ set(z.namelist())
    for name in files:
        if name != "uses.json":
            assert z.read(name) == (root / name).read_bytes(), name
        if name.endswith(".json"):
            json.loads(z.read(name))
    def load(path):
        return json.loads(z.read(path + ".json"))
    data = "data/baggage_horizon/"
    assets = "assets/baggage_horizon/"
    item = load(data + "recipe/carrier")["result"]["id"]
    assert item == "baggage_horizon:carrier"
    assert load(data + "horizon/creative_tab/travel")["items"] == [item]
    assert load(data + "horizon/menu/cargo")["slots"] == 27
    assert load(data + "horizon/item/carrier")["max_stack_size"] == 1
    assert load(assets + "items/carrier")["model"]["model"] == "baggage_horizon:item/carrier"
    model = load(assets + "models/item/carrier")
    assert len(model["elements"]) == 20
    for part in model["elements"]:
        assert len(part["faces"]) == 6
        for face in part["faces"].values():
            assert face["texture"][1:] in model["textures"]
with ZipFile(dest,"w",compression=ZIP_DEFLATED) as z:
    z.write(mod,mod.name)
    z.write(root / "README.md","README-RU.md")
    if (root/"scripts/content.py").exists():
        z.write(root/"scripts/content.py","scripts/content.py")
    z.write(root/"scripts/bundle.py","scripts/bundle.py")
with ZipFile(dest) as z:
    assert z.testzip() is None and z.read(mod.name) == mod.read_bytes()
print(hashlib.sha256(dest.read_bytes()).hexdigest(),dest)
