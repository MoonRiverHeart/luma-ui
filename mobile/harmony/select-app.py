"""Select a standalone entry in a disposable copy of the ArkUI project."""
from pathlib import Path
import shutil
import sys

root = Path(sys.argv[1])
kind = sys.argv[2]
title = {"video": "Video", "moments": "Moments"}[kind]


def replace(path, old, new):
    file = root / path
    text = file.read_text()
    assert text.count(old) == 1, path
    file.write_text(text.replace(old, new))


replace('AppScope/app.json5', 'dev.luma.demo', f'dev.luma.{kind}')
replace('AppScope/resources/base/element/string.json', '"Luma UI"', f'"Luma {title}"')
replace('entry/src/main/ets/pages/Index.ets', 'this.viewId = luma.create();',
        f'this.viewId = luma.create{title}();')
if kind == 'video':
    replace('entry/src/main/module.json5', '"abilities":',
            '"requestPermissions": [{"name":"ohos.permission.INTERNET"}],\n    "abilities":')
shutil.copyfile(Path(__file__).resolve().parents[2] / f"icons/{kind}.png",
                root / "AppScope/resources/base/media/launcher.png")
