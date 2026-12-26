import { media } from '@kit.MediaKit';
import { camera } from '@kit.CameraKit';
import { pasteboard } from '@kit.BasicServicesKit';
import { image } from '@kit.ImageKit';
import { common, abilityAccessCtrl } from '@kit.AbilityKit';
import { fileIo, picker } from '@kit.CoreFileKit';
import { photoAccessHelper } from '@kit.MediaLibraryKit';
import { window, FrameCallback } from '@kit.ArkUI';
import luma from 'libluma.so';

class NextFrame extends FrameCallback {
  private draw: () => void;

  constructor(draw: () => void) {
    super();
    this.draw = draw;
  }

  onFrame(_time: number): void {
    this.draw();
  }
}

interface PointerSample {
  phase: number;
  id: number;
  x: number;
  y: number;
}

interface SelectedImage {
  width: number;
  height: number;
  bytes: ArrayBuffer;
}

@Entry
@Component
struct Index {
  @State private pixels: image.PixelMap | undefined = undefined;
  private back: image.PixelMap | undefined = undefined;
  private viewId: number = 0;
  private w: number = 0;
  private h: number = 0;
  private density: number = 1;
  private revision: number = 0;
  private displayedRevision: number = -1;
  private timer: number = -1;
  private visible: boolean = true;
  private starting: boolean = true;
  private scheduled: boolean = false;
  private rendering: boolean = false;
  private suspendAfterFrame: boolean = false;
  private dirty: boolean = false;
  private insetsDirty: boolean = true;
  private events: PointerSample[] = [];
  private fingers: Set<number> = new Set<number>();
  @State private videoURL: string = '';
  @State private videoLeft: number = 0;
  @State private videoTop: number = 0;
  @State private videoBottom: number = 0;
  private surface: XComponentController = new XComponentController();
  private player: media.AVPlayer | undefined = undefined;
  private gain: number = -1;
  private full: boolean = false;

  private setFull(value: boolean): void {
    if (value === this.full) return;
    this.full = value;
    this.host?.setWindowSystemBarEnable(value ? [] : ['status'])
      .catch(() => console.warn('System bars unchanged'));
    this.insetsDirty = true;
  }

  private stopMedia(): void {
    const player = this.player;
    this.player = undefined;
    this.videoURL = '';
    this.gain = -1;
    this.setFull(false);
    player?.release().catch(() => {});
  }

  private async openMedia(): Promise<void> {
    const url = this.videoURL;
    try {
      const player = await media.createAVPlayer();
      if (!this.visible || !url || url !== this.videoURL) {
        await player.release();
        return;
      }
      this.player = player;
      const failed = (): void => {
        if (player === this.player) this.reportVideo(4, 0);
      };
      player.on('error', failed);
      player.on('timeUpdate', (ms: number) => {
        if (player === this.player && this.playback > 0) this.reportVideo(this.playback, ms / 1000);
      });
      player.on('stateChange', (state: media.AVPlayerState) => {
        if (player !== this.player) return;
        if (state === 'initialized') {
          player.surfaceId = this.surface.getXComponentSurfaceId();
          player.prepare().catch(failed);
        } else if (state === 'prepared') {
          this.mediaDuration = player.duration / 1000;
          this.gain = luma.videoVolume(this.viewId);
          player.setVolume(this.gain);
          player.play().catch(failed);
        } else if (state === 'playing') this.reportVideo(1, player.currentTime / 1000);
        else if (state === 'paused') this.reportVideo(2, player.currentTime / 1000);
        else if (state === 'completed') this.reportVideo(3, this.mediaDuration);
      });
      const headers: Record<string, string> = {
        'Referer': 'https://www.bilibili.com/',
        'User-Agent': 'Mozilla/5.0 LumaUI/0.5.0'
      };
      await player.setMediaSource(media.createMediaSourceWithUrl(url, headers));
    } catch {
      if (url === this.videoURL) this.reportVideo(4, 0);
    }
  }
  private mediaDuration: number = 0;
  private mediaTime: number = 0;
  private playback: number = 0;
  private clockChanged: boolean = false;

  private reportVideo(state: number, position: number): void {
    if (!this.videoURL || !this.visible) return;
    this.mediaTime = position;
    this.playback = state;
    this.clockChanged = true;
    this.requestFrame();
  }

  onBackPress(): boolean {
    if (!this.videoURL) return false;
    luma.closeVideo(this.viewId);
    if (this.full) this.setFull(false);
    else this.stopMedia();
    this.requestFrame();
    return true;
  }
  private selected: SelectedImage | undefined = undefined;
  @State private dark: boolean = false;
  @State private editing: boolean = false;
  @State private draft: string = '';
  @State private localMedia: string = '';
  private desktop: boolean = false;
  private styled: boolean = false;
  private host: window.Window | undefined = undefined;
  private onAvoidArea = (): void => {
    this.insetsDirty = true;
    this.requestFrame();
  };

  // Keep the system launch window until ArkUI has loaded the first real frame.
  private revealPage(): void {
    if (!this.starting) return;
    this.starting = false;
    const context = this.getUIContext().getHostContext() as common.UIAbilityContext;
    context?.windowStage?.removeStartingWindow().catch(() => console.warn('Launch window already closed'));
  }

  private styleBars(dark: boolean): void {
    const host = this.host;
    if (!host || (this.styled && dark === this.dark)) return;
    this.styled = true;
    this.dark = dark;
    host.setWindowSystemBarProperties({
      statusBarColor: '#00000000',
      statusBarContentColor: dark ? '#FFFFFF' : '#292823'
    }).catch(() => {
      this.styled = false;
      console.warn('Status bar style unchanged');
    });
  }

  private updateInsets(): void {
    const host = this.host;
    if (!host || !this.insetsDirty) return;
    this.insetsDirty = false;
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
      this.styleBars(false);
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
    this.closeCamera();
    this.localMedia = '';
    this.stopMedia();
    this.visible = false;
    this.revision++;
    clearTimeout(this.timer);
    this.scheduled = false;
    this.fingers.clear();
    this.events = [];
    this.selected = undefined;
    this.pixels = undefined;
    this.back = undefined;
    if (this.rendering) this.suspendAfterFrame = true;
    else luma.suspend(this.viewId);
  }

  onPageShow(): void {
    this.visible = true;
    this.insetsDirty = true;
    this.requestFrame();
  }

  private requestFrame(redraw: boolean = true): void {
    if (redraw) {
      clearTimeout(this.timer);
      this.dirty = true;
    }
    if (!this.visible || !this.viewId || !this.w || !this.h || this.scheduled || this.rendering) return;
    this.scheduled = true;
    const revision = this.revision;
    this.getUIContext().postFrameCallback(new NextFrame(() => {
      if (revision !== this.revision) return;
      this.scheduled = false;
      this.draw();
    }));
  }

  private async draw(): Promise<void> {
    if (this.rendering || !this.visible || !this.viewId || !this.w || !this.h) return;
    const id = this.viewId;
    const revision = this.revision;
    this.rendering = true;
    let redraw = this.dirty;
    this.dirty = false;
    try {
      try {
        this.updateInsets();
      } catch {
        console.warn('Avoid areas unavailable in this window mode');
      }
      const selected = this.selected;
      if (selected) {
        this.selected = undefined;
        luma.loadImage(id, selected.width, selected.height, selected.bytes);
      }
      for (const point of this.events) {
        if (luma.touch(id, point.phase, point.id, point.x, point.y)) redraw = true;
      }
      this.events = [];
      if (this.clockChanged && this.videoURL) {
        this.clockChanged = false;
        luma.videoStatus(id, this.playback, this.mediaTime, this.mediaDuration);
        redraw = true;
      }
      if (!redraw) return;
      clearTimeout(this.timer);
      // Only the back buffer may be written while ArkUI displays the front.
      const target = this.back ?? image.createPixelMapSync({
        size: { width: this.w, height: this.h },
        editable: true,
        pixelFormat: image.PixelMapFormat.RGBA_8888
      });
      this.back = undefined;
      const result = await luma.render(id, this.w, this.h, this.density, target);
      if (revision !== this.revision || !this.visible || id !== this.viewId) return;
      if (result < 0) {
        this.revealPage();
        console.error('Luma frame could not be written');
        return;
      }
      this.back = this.displayedRevision === revision ? this.pixels : undefined;
      this.pixels = target;
      this.displayedRevision = revision;
      this.styleBars(result === 1);
      const copy = luma.takeCopy(id);
      if (copy) {
        const data = pasteboard.createData(pasteboard.MIMETYPE_TEXT_PLAIN, copy);
        pasteboard.getSystemPasteboard().setData(data).catch(() => console.warn('Clipboard unavailable'));
      }
      const url = luma.takeVideo(id);
      if (url || this.videoURL) {
        this.videoLeft = luma.videoLeft(id);
        this.videoTop = luma.videoTop(id);
        this.videoBottom = luma.videoBottom(id);
        if (url) {
          this.clockChanged = false;
          this.mediaTime = 0;
          this.mediaDuration = 0;
          this.playback = 0;
          this.videoURL = url;
        }
        this.setFull(luma.videoFullscreen(id) !== 0);
        if (this.full) this.videoTop = 0;
        const nativePlayer = this.player;
        if (!this.full && this.videoTop === 0) {
          this.stopMedia();
        } else if (nativePlayer && this.playback > 0 && this.playback < 4) {
          const v = luma.videoVolume(id);
          if (this.gain !== v) {
            nativePlayer.setVolume(v);
            this.gain = v;
          }
          const cmd = luma.videoCommand(id);
          if (cmd === -1) await nativePlayer.pause();
          else if (cmd === -2) {
            if (this.playback === 3) nativePlayer.seek(0);
            await nativePlayer.play();
          } else if (cmd >= 0) nativePlayer.seek(cmd);
        }
      }
      const request = luma.takeImageRequest(id);
      const intent = this.desktop ? luma.takeDesktopIntent(id) : '';
      if (intent) this.openTarget(intent);
      if (request) this.chooseImage(id, request === 2);
      const wait = luma.delay(id);
      if (wait >= 0 && wait <= 16) this.dirty = true;
      else if (wait > 16) this.timer = setTimeout(() => this.requestFrame(), wait);
    } catch {
      this.revealPage();
      console.error('Luma frame failed');
    } finally {
      this.rendering = false;
      if (this.suspendAfterFrame) {
        this.suspendAfterFrame = false;
        if (this.viewId === id) luma.suspend(id);
      }
      if (this.visible && (this.dirty || this.events.length)) this.requestFrame(false);
    }
  }

  private dispatch(event: TouchEvent): void {
    let phase: number;
    switch (event.type) {
      case TouchType.Down: phase = 0; break;
      case TouchType.Move: phase = 1; break;
      case TouchType.Up: phase = 2; break;
      case TouchType.Cancel:
        this.fingers.forEach((finger: number) => {
          this.events.push({ phase: 3, id: finger, x: 0, y: 0 });
        });
        this.fingers.clear();
        this.requestFrame(false);
        return;
      default: return;
    }
    for (const p of event.changedTouches) {
      if (phase === 0) this.fingers.add(p.id);
      if (!this.fingers.has(p.id)) continue;
      if (phase === 2) this.fingers.delete(p.id);
      const sample: PointerSample = {
        phase: phase, id: p.id, x: p.x * this.density, y: p.y * this.density
      };
      const last = this.events.length - 1;
      if (phase === 1 && last >= 0 && this.events[last].phase === 1 && this.events[last].id === p.id) {
        this.events[last] = sample;
      } else {
        this.events.push(sample);
      }
    }
    if (this.events.length) this.requestFrame(false);
  }

  private async openTarget(target: string): Promise<void> {
    if (target.startsWith('edit:')) {
      this.draft = target.substring(5);
      this.editing = true;
      return;
    }
    try {
      const context = this.getUIContext().getHostContext() as common.UIAbilityContext;
      if (target === 'audio' || target === 'video') {
        const choose = new picker.DocumentViewPicker(context);
        const files = await choose.select({ maxSelectNumber: 1 });
        if (files.length === 0) return;
        this.localMedia = files[0];
      }
    } catch {
      this.getUIContext().getPromptAction().showToast({ message: '无法选择媒体' });
    }
  }

  @State private previewing: boolean = false;
  private lens: XComponentController = new XComponentController();
  private session?: camera.PhotoSession;
  private input?: camera.CameraInput;
  private preview?: camera.PreviewOutput;
  private output?: camera.PhotoOutput;

  private closeCamera(): void {
    this.previewing = false;
    this.session?.release().catch(() => {});
    this.preview?.release().catch(() => {});
    this.output?.release().catch(() => {});
    this.input?.close().catch(() => {});
    this.session = undefined;
    this.preview = undefined;
    this.output = undefined;
    this.input = undefined;
  }

  private async openCamera(): Promise<void> {
    try {
      const ctx = this.getUIContext().getHostContext() as common.UIAbilityContext;
      const manager = camera.getCameraManager(ctx);
      const device = manager.getSupportedCameras()[0];
      const caps = manager.getSupportedOutputCapability(device, camera.SceneMode.NORMAL_PHOTO);
      const input = manager.createCameraInput(device);
      this.input = input;
      await input.open();
      if (this.input !== input) { await input.close(); return; }
      const profile = caps.previewProfiles.find((p: camera.Profile) => p.size.width === 1280);
      this.preview = manager.createPreviewOutput(profile ?? caps.previewProfiles[0], this.lens.getXComponentSurfaceId());
      const jpeg = caps.photoProfiles.find((p: camera.Profile) => p.format === camera.CameraFormat.CAMERA_FORMAT_JPEG);
      this.output = manager.createPhotoOutput(jpeg);
      this.output.on('photoAvailable', async (err, photo: camera.Photo) => {
        if (err || !photo) { this.closeCamera(); return; }
        try {
          const component = await photo.main.getComponent(image.ComponentType.JPEG);
          await this.chooseImage(this.viewId, false, component.byteBuffer);
        } finally {
          await photo.release();
          this.closeCamera();
        }
      });
      const session = manager.createSession<camera.PhotoSession>(camera.SceneMode.NORMAL_PHOTO);
      this.session = session;
      session.beginConfig();
      session.addInput(input);
      session.addOutput(this.preview);
      session.addOutput(this.output);
      await session.commitConfig();
      if (this.session === session) await session.start();
    } catch {
      this.closeCamera();
      this.getUIContext().getPromptAction().showToast({ message: '镜头暂时不可用' });
    }
  }

  private async chooseImage(id: number, capture: boolean, jpeg?: ArrayBuffer): Promise<void> {
    let file: fileIo.File | undefined;
    let source: image.ImageSource | undefined;
    let pixels: image.PixelMap | undefined;
    try {
      if (capture) {
        const ctx = this.getUIContext().getHostContext() as common.UIAbilityContext;
        const grants = await abilityAccessCtrl.createAtManager().requestPermissionsFromUser(ctx, ['ohos.permission.CAMERA']);
        this.previewing = grants.authResults[0] === 0;
        return;
      }
      if (jpeg) {
        source = image.createImageSource(jpeg);
      } else {
        const picker = new photoAccessHelper.PhotoViewPicker();
        const options = new photoAccessHelper.PhotoSelectOptions();
        options.MIMEType = photoAccessHelper.PhotoViewMIMETypes.IMAGE_TYPE;
        options.maxSelectNumber = 1;
        const result = await picker.select(options);
        if (!result.photoUris.length) return;
        const uri = result.photoUris[0];
        file = await fileIo.open(uri, fileIo.OpenMode.READ_ONLY);
        source = image.createImageSource(file.fd);
      }
      const size = (await source.getImageInfo()).size;
      const scale = Math.min(1, Math.sqrt((this.desktop ? 2097152 : 8388608) / (size.width * size.height)),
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
        this.selected = { width: width, height: height, bytes: bytes };
        this.requestFrame();
      }
    } catch {
      console.warn('No image selected or image could not be loaded');
    } finally {
      if (pixels) await pixels.release();
      if (source) await source.release();
      if (file) await fileIo.close(file);
    }
  }

  build() {
    Stack() {
      if (this.videoURL) {
        Column() {
          XComponent({ id: 'luma-video', type: XComponentType.SURFACE, controller: this.surface })
            .onLoad(() => { this.openMedia(); })
            .layoutWeight(1).width('100%')
        }.width('100%').height('100%').backgroundColor('#000000')
          .padding({ left: this.videoLeft, top: this.videoTop, bottom: this.videoBottom })
      }
      if (this.pixels !== undefined) {
        Image(this.pixels).syncLoad(true).width('100%').height('100%').objectFit(ImageFit.Fill)
          .onComplete(() => this.revealPage())
          .onError(() => this.revealPage())
      } else {
        Image($r('app.media.launcher')).syncLoad(true).width(80).height(80)
      }
      if (this.previewing) {
        Column({ space: 12 }) {
          XComponent({ id: 'desktop-lens', type: XComponentType.SURFACE, controller: this.lens })
            .width('100%').layoutWeight(1).onLoad(() => { this.openCamera(); })
          Row({ space: 12 }) {
            Button('取消').onClick(() => { this.closeCamera(); })
            Button('拍照').onClick(() => { this.output?.capture().catch(() => { this.closeCamera(); }); })
          }
        }.padding(14).width('94%').height('78%').borderRadius(24).backgroundColor('#131928')
      }
      if (this.localMedia) {
        Column({ space: 12 }) {
          Video({ src: this.localMedia }).autoPlay(true).controls(true).width('100%').layoutWeight(1)
          Button('关闭').onClick(() => { this.localMedia = ''; })
        }.padding(14).width('96%').height('76%').borderRadius(24).backgroundColor('#131928')
      }
      if (this.editing) {
        Column({ space: 12 }) {
          TextArea({ text: this.draft }).height(128).onChange((value: string) => { this.draft = value; })
          Row({ space: 12 }) {
            Button('取消').onClick(() => { this.editing = false; })
            Button('完成').onClick(() => {
              luma.commitText(this.viewId, this.draft);
              this.editing = false;
              this.requestFrame();
            })
          }
        }.padding(18).width('92%').borderRadius(22).backgroundColor('#eff4ff')
      }

    }
    .backgroundColor(this.dark ? '#262624' : $r('app.color.launch'))
    .width('100%').height('100%')
    .expandSafeArea([SafeAreaType.SYSTEM, SafeAreaType.CUTOUT])
    .onAreaChange((_previous: Area, current: Area) => {
      const density = vp2px(1);
      const w = Math.round(Number(current.width) * density);
      const h = Math.round(Number(current.height) * density);
      if (w === this.w && h === this.h && density === this.density) return;
      this.w = w;
      this.h = h;
      this.density = density;
      this.revision++;
      this.scheduled = false;
      this.back = undefined;
      this.events = [];
      this.fingers.clear();
      this.insetsDirty = true;
      this.requestFrame();
    })
    .onTouch((event: TouchEvent) => { if (!this.editing && !this.previewing && !this.localMedia) this.dispatch(event); })
  }
}
