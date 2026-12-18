import { image } from '@kit.ImageKit';
import { fileIo } from '@kit.CoreFileKit';
import { photoAccessHelper } from '@kit.MediaLibraryKit';
import { window } from '@kit.ArkUI';
import luma from 'libluma.so';

@Entry
@Component
struct Index {
  @State private pixels: image.PixelMap | undefined = undefined;
  private viewId: number = 0;
  private w: number = 0;
  private h: number = 0;
  private timer: number = -1;
  private visible: boolean = true;
  private host: window.Window | undefined = undefined;
  private onAvoidArea = (): void => {
    this.updateInsets();
    this.draw();
  };

  private updateInsets(): void {
    const host = this.host;
    if (!host) return;
    const cutout = host.getWindowAvoidArea(window.AvoidAreaType.TYPE_CUTOUT);
    const bars = host.getWindowAvoidArea(window.AvoidAreaType.TYPE_SYSTEM);
    const nav = host.getWindowAvoidArea(window.AvoidAreaType.TYPE_NAVIGATION_INDICATOR);
    luma.safeInsets(this.viewId,
      Math.max(cutout.leftRect.width, bars.leftRect.width),
      Math.max(cutout.topRect.height, bars.topRect.height),
      Math.max(cutout.rightRect.width, bars.rightRect.width),
      Math.max(cutout.bottomRect.height, bars.bottomRect.height, nav.bottomRect.height));
  }

  aboutToAppear(): void {
    this.viewId = luma.create();
    const name = this.getUIContext().getWindowName();
    if (name) {
      this.host = window.findWindow(name);
      this.host.on('avoidAreaChange', this.onAvoidArea);
      this.updateInsets();
    }
  }

  aboutToDisappear(): void {
    this.host?.off('avoidAreaChange', this.onAvoidArea);
    this.host = undefined;
    this.onPageHide();
    luma.destroy(this.viewId);
    this.viewId = 0;
  }

  onPageHide(): void {
    this.visible = false;
    clearTimeout(this.timer);
    this.pixels = undefined;
    luma.suspend(this.viewId);
  }

  onPageShow(): void {
    this.visible = true;
    this.draw();
  }

  private async chooseImage(id: number): Promise<void> {
    let file: fileIo.File | undefined;
    let source: image.ImageSource | undefined;
    let pixels: image.PixelMap | undefined;
    try {
      const picker = new photoAccessHelper.PhotoViewPicker();
      const options = new photoAccessHelper.PhotoSelectOptions();
      options.MIMEType = photoAccessHelper.PhotoViewMIMETypes.IMAGE_TYPE;
      options.maxSelectNumber = 1;
      const result = await picker.select(options);
      if (!result.photoUris.length) return;
      file = await fileIo.open(result.photoUris[0], fileIo.OpenMode.READ_ONLY);
      source = image.createImageSource(file.fd);
      const size = (await source.getImageInfo()).size;
      const scale = Math.min(1, Math.sqrt(8388608 / (size.width * size.height)),
        16384 / Math.max(size.width, size.height));
      const width = Math.max(1, Math.floor(size.width * scale));
      const height = Math.max(1, Math.floor(size.height * scale));
      pixels = await source.createPixelMap({
        desiredSize: { width: width, height: height },
        desiredPixelFormat: image.PixelMapFormat.RGBA_8888
      });
      const bytes = new ArrayBuffer(width * height * 4);
      await pixels.readPixelsToBuffer(bytes);
      if (id === this.viewId) {
        luma.loadImage(id, width, height, bytes);
        this.draw();
      }
    } catch {
      console.warn('No image selected or image could not be loaded');
    } finally {
      if (pixels) await pixels.release();
      if (source) await source.release();
      if (file) await fileIo.close(file);
    }
  }

  private draw(): void {
    clearTimeout(this.timer);
    if (!this.visible || this.viewId === 0 || this.w < 1 || this.h < 1) return;
    const data = luma.render(this.viewId, this.w, this.h, vp2px(1));
    if (data === undefined) return;
    this.pixels = image.createPixelMapSync(data, {
      size: { width: this.w, height: this.h },
      srcPixelFormat: image.PixelMapFormat.RGBA_8888,
      pixelFormat: image.PixelMapFormat.RGBA_8888
    });
    const wait = luma.delay(this.viewId);
    if (luma.takeImageRequest(this.viewId)) this.chooseImage(this.viewId);
    if (wait >= 0) {
      this.timer = setTimeout(() => { this.draw(); }, wait);
    }
  }

  private dispatch(event: TouchEvent): void {
    let phase: number = 3;
    switch (event.type) {
      case TouchType.Down: phase = 0; break;
      case TouchType.Move: phase = 1; break;
      case TouchType.Up: phase = 2; break;
      case TouchType.Cancel: phase = 3; break;
      default: return;
    }
    let dirty: boolean = false;
    for (let i = 0; i < event.changedTouches.length; i++) {
      const point = event.changedTouches[i];
      if (luma.touch(this.viewId, phase, point.id, vp2px(point.x), vp2px(point.y))) dirty = true;
    }
    if (dirty) this.draw();
  }

  build() {
    Stack() {
      if (this.pixels !== undefined) {
        Image(this.pixels).width('100%').height('100%').objectFit(ImageFit.Fill)
      }
    }
    .width('100%').height('100%')
    .expandSafeArea([SafeAreaType.SYSTEM, SafeAreaType.CUTOUT])
    .onAreaChange((_previous: Area, current: Area) => {
      this.w = Math.round(vp2px(Number(current.width)));
      this.h = Math.round(vp2px(Number(current.height)));
      this.updateInsets();
      this.draw();
    })
    .onTouch((event: TouchEvent) => this.dispatch(event))
  }
}
