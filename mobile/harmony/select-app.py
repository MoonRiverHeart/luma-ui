"""Select a standalone entry in a disposable copy of the ArkUI project."""
from pathlib import Path
import shutil
import sys

root = Path(sys.argv[1])
kind = sys.argv[2]
title = {"video": "Video", "moments": "Moments", "desktop": "Desktop"}[kind]


def replace(path, old, new):
    file = root / path
    text = file.read_text()
    assert text.count(old) == 1, path
    file.write_text(text.replace(old, new))


replace('AppScope/app.json5', 'dev.luma.demo', f'dev.luma.{kind}')
replace('AppScope/resources/base/element/string.json', '"Luma UI"', f'"Luma {title}"')
replace('entry/src/main/ets/pages/Index.ets', 'this.viewId = luma.create();',
        'this.desktop = true;\n    this.viewId = luma.createDesktop((this.getUIContext().getHostContext() as common.UIAbilityContext).filesDir);'
        if kind == 'desktop' else f'this.viewId = luma.create{title}();')
if kind in ('video', 'desktop'):
    permissions = '{"name":"ohos.permission.INTERNET"}'
    if kind == 'desktop':
        permissions += (',{"name":"ohos.permission.CAMERA","reason":"$string:camera_reason",'
                        '"usedScene":{"abilities":["EntryAbility"],"when":"inuse"}}')
        strings = root / 'entry/src/main/resources/base/element/camera.json'
        strings.parent.mkdir(exist_ok=True, parents=True)
        strings.write_text('{"string":[{"name":"camera_reason","value":"在相机窗口中预览并拍照"}]}')
    replace('entry/src/main/module.json5', '"abilities":',
            '"requestPermissions": [' + permissions + '],\n    "abilities":')
shutil.copyfile(Path(__file__).resolve().parents[2] / f"icons/{kind}.png",
                root / "AppScope/resources/base/media/launcher.png")
