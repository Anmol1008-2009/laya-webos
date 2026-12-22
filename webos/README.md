# webOS Packaging Notes

`slint-webos`'s `tools/package.py` verifies the compiled `armv7-unknown-linux-gnueabi` ELF binary and packages it into an installable `.ipk`.

## Manifest Requirements (`appinfo.json`)
- `"type": "native"`
- `"main": "app"` *(required by `slint-webos` packager)*
- `"icon": "icon.png"`
- `"nativeLifeCycleInterfaceVersion": 2`
- `"handlesRelaunch": true`

## Packaging Command (inside `laya-webos-build` Docker image)
```bash
crate_dir=$(cargo metadata --format-version 1 --filter-platform armv7-unknown-linux-gnueabi | \
  python3 -c 'import json, pathlib, sys; pkgs = json.load(sys.stdin)["packages"]; print(pathlib.Path(next(x for x in pkgs if x["name"] == "slint-webos")["manifest_path"]).parent)')

python3 "$crate_dir/tools/package.py" \
  --binary target/armv7-unknown-linux-gnueabi/release/laya-webos \
  --appinfo webos/appinfo.json \
  --icon webos/icon.png
```
