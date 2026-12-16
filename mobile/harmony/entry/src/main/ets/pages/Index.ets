import { image } from '@kit.ImageKit';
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

  aboutToAppear(): void {
    this.viewId = luma.create();
  }

  aboutToDisappear(): void {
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
    .onAreaChange((_previous: Area, current: Area) => {
      this.w = Math.round(vp2px(Number(current.width)));
      this.h = Math.round(vp2px(Number(current.height)));
      this.draw();
    })
    .onTouch((event: TouchEvent) => this.dispatch(event))
  }
}
