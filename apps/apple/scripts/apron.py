"""Pack the local flight line for WebKit without a server or network permissions."""
import base64
from pathlib import Path
import sys

root = Path(__file__).resolve().parents[3]
site = root / "apps/spellrun"
vendor = root / "web/wwwroot/vendor"
output = Path(sys.argv[1])
output.mkdir(exist_ok=True, parents=True)


def encoded(data):
    return base64.b64encode(data).decode("ascii")


def module(name, dependencies=()):
    text = (site / name).read_text() if name != "three.module.js" else (vendor / name).read_text()
    if name == "scene.mjs":
        for asset in ("char_pilot.glb", "f15_lod1.glb", "f15_color.webp", "f15_detail.webp"):
            path = site / asset if asset.startswith("char") else root / "core/assets/models" / asset
            mime = "image/webp" if asset.endswith(".webp") else "application/octet-stream"
            text = text.replace("./" + asset, f"data:{mime};base64,{encoded(path.read_bytes())}")
    data = 'decode("' + encoded(text.encode()) + '")'
    for dep in dependencies:
        data += f'.replace("./{dep}",{dep.split(".")[0]})'
    return f'const {name.split(".")[0]}=source({data});'


script = [
    'const decode=s=>new TextDecoder().decode(Uint8Array.from(atob(s),c=>c.charCodeAt(0)));',
    'const source=s=>URL.createObjectURL(new Blob([s],{type:"text/javascript"}));',
    module("three.module.js"), module("race.mjs"), module("stride.mjs"),
    module("helmet.mjs", ["three.module.js"]),
    module("pilot.mjs", ["three.module.js", "stride.mjs", "helmet.mjs"]),
    module("scene.mjs", ["three.module.js", "race.mjs", "pilot.mjs"]),
    module("game.mjs", ["scene.mjs", "race.mjs"]), 'await import(game);',
]
html = (site / "index.html").read_text().replace('../?flight', 'apron://fly').replace(
    '../?storm&amp;map=canyon', 'apron://storm')
html = html.replace('<html lang=', '<html data-apron lang=').replace('<script type="module" src="./game.mjs"></script>',
                    '<script type="module">' + '\n'.join(script) + '</script>')
(output / "apron.html").write_text(html)
(output / "three-LICENSE.txt").write_bytes((vendor / "three/LICENSE").read_bytes())
