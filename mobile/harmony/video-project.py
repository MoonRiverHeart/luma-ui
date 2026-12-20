"""Select the standalone video entry in a disposable copy of the ArkUI project."""
import sys
from pathlib import Path
import shutil

root = Path(sys.argv[1])
def replace(path, old, new):
    file = root / path
    text = file.read_text()
    assert text.count(old) == 1, path
    file.write_text(text.replace(old, new))

replace('AppScope/app.json5', 'dev.luma.demo', 'dev.luma.video')
replace('AppScope/resources/base/element/string.json', '"Luma UI"', '"Luma Video"')
replace('entry/src/main/ets/pages/Index.ets', 'this.viewId = luma.create();', 'this.viewId = luma.createVideo();')
replace('entry/src/main/module.json5', '"abilities":', '"requestPermissions": [{"name":"ohos.permission.INTERNET"}],\n    "abilities":')
shutil.copyfile(Path(__file__).resolve().parents[2] / "icons/video.png", root / "AppScope/resources/base/media/launcher.png")
