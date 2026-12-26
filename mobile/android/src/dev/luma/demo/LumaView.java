package dev.luma.demo;

import android.content.Context;
import android.content.ClipData;
import android.content.ClipboardManager;
import java.nio.charset.StandardCharsets;
import android.widget.FrameLayout;
import android.widget.VideoView;
import android.net.Uri;
import android.view.Gravity;
import android.media.MediaPlayer;
import java.util.HashMap;
import android.view.ViewGroup;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.os.Build;
import android.media.AudioTrack;
import android.media.AudioManager;
import android.media.AudioFormat;
import android.view.DisplayCutout;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.MotionEvent;
import android.view.View;

public final class LumaView extends View {
    static { System.loadLibrary("luma"); }
    private static native int create();
    private static native int createVideo();
    private static native int createMoments();
    private static native int createDesktop(String root);
    private static native float videoVolume(int view);
    private static native boolean videoFullscreen(int view);
    private MediaPlayer media;
    private float lastVolume = -1;
    private boolean fullscreen;
    private static native void destroy(int view);
    private static native void suspend(int view);
    private static native String takeVideo(int view);
    private static native byte[] takeDesktopIntent(int view);
    private static native void commitText(int view, byte[] text);
    private static native byte[] takeCopy(int view);
    private static native float videoLeft(int view);
    private static native float videoTop(int view);
    private static native boolean closeVideo(int view);
    private static native float videoBottom(int view);
    private static native int videoCommand(int view);
    private static native void videoStatus(int view, double seconds, double duration, int state);
    private VideoView player;
    private FrameLayout playerHost;
    private boolean prepared, rendering, ended;
    private boolean suspended;
    private Runnable removeBackHandler;

    boolean backFromVideo() {
        boolean wasFull = videoFullscreen(handle);
        if (!closeVideo(handle)) return false;
        if (!wasFull) removePlayer();
        invalidate();
        return true;
    }

    private void removePlayer() {
        VideoView old = player;
        if (old == null) return;
        player = null;
        media = null;
        lastVolume = -1;
        prepared = rendering = ended = false;
        if (removeBackHandler != null) {
            removeBackHandler.run();
            removeBackHandler = null;
        }
        old.stopPlayback();
        if (playerHost.getParent() != null) ((ViewGroup) playerHost.getParent()).removeView(playerHost);
        playerHost = null;
    }

    private void reportVideo() {
        if (player == null || !prepared || !rendering) return;
        videoStatus(handle, player.getCurrentPosition() / 1000.0, player.getDuration() / 1000.0,
                ended ? 3 : player.isPlaying() ? 1 : 2);
    }

    private void applyVolume() {
        float v = videoVolume(handle);
        if (media != null && v != lastVolume) {
            media.setVolume(v, v);
            lastVolume = v;
        }
    }

    private void setFullscreen(boolean value) {
        if (fullscreen == value) return;
        fullscreen = value;
        if (Build.VERSION.SDK_INT >= 30 && getWindowInsetsController() != null) {
            WindowInsetsController wc = getWindowInsetsController();
            if (value) wc.hide(WindowInsets.Type.systemBars());
            else wc.show(WindowInsets.Type.statusBars());
        } else {
            int flags = getSystemUiVisibility();
            setSystemUiVisibility(value ? flags | SYSTEM_UI_FLAG_FULLSCREEN : flags & ~SYSTEM_UI_FLAG_FULLSCREEN);
        }
        requestApplyInsets();
    }

    private void syncPlayer() {
        if (suspended || handle == 0 || !(getParent() instanceof FrameLayout)) return;
        float density = getResources().getDisplayMetrics().density;
        int top = Math.round(videoTop(handle) * density);
        setFullscreen(videoFullscreen(handle));
        if (fullscreen) top = 0;
        if (top == 0 && !fullscreen) { removePlayer(); return; }
        int left = Math.round(videoLeft(handle) * density);
        int bottom = Math.round(videoBottom(handle) * density);
        if (player != null) {
            FrameLayout.LayoutParams params = (FrameLayout.LayoutParams) playerHost.getLayoutParams();
            if (params.leftMargin != left || params.topMargin != top || params.bottomMargin != bottom) {
                params.setMargins(left, top, 0, bottom);
                playerHost.setLayoutParams(params);
            }
            if (!prepared) return;
            applyVolume();
            int cmd = videoCommand(handle);
            if (cmd == -2) {
                if (ended) player.seekTo(0);
                ended = false;
                player.start();
            } else if (cmd == -1) {
                player.pause();
            } else if (cmd >= 0) {
                ended = false;
                player.seekTo(cmd);
            }
            if (cmd != -3) invalidate();
            return;
        }
        String url = takeVideo(handle);
        if (url == null) return;
        VideoView video = new VideoView(getContext());
        player = video;
        video.setOnPreparedListener(mp -> {
            if (video != player) return;
            media = mp;
            applyVolume();
            prepared = true;
            mp.setOnSeekCompleteListener(v -> { if (player == video) invalidate(); });
            video.start();
            invalidate();
        });
        video.setOnInfoListener((mp, what, extra) -> {
            if (video == player && what == MediaPlayer.MEDIA_INFO_VIDEO_RENDERING_START) {
                rendering = true;
                invalidate();
            }
            return false;
        });
        video.setOnCompletionListener(mp -> {
            if (video == player) { rendering = ended = true; invalidate(); }
        });
        video.setOnErrorListener((mp, what, extra) -> {
            if (video == player) {
                prepared = false;
                videoStatus(handle, 0, 0, 4);
                invalidate();
            }
            return true;
        });
        // Center the aspect-fitted VideoView inside the canvas, not the window.
        int fill = ViewGroup.LayoutParams.MATCH_PARENT;
        playerHost = new FrameLayout(getContext());
        playerHost.addView(video, new FrameLayout.LayoutParams(fill, fill, Gravity.CENTER));
        FrameLayout.LayoutParams params = new FrameLayout.LayoutParams(fill, fill, Gravity.TOP | Gravity.LEFT);
        params.setMargins(left, top, 0, bottom);
        ((FrameLayout) getParent()).addView(playerHost, 0, params);
        if (Build.VERSION.SDK_INT >= 33) {
            android.window.OnBackInvokedDispatcher dispatcher = findOnBackInvokedDispatcher();
            if (dispatcher != null) {
                android.window.OnBackInvokedCallback back = this::backFromVideo;
                dispatcher.registerOnBackInvokedCallback(
                        android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT, back);
                removeBackHandler = () -> dispatcher.unregisterOnBackInvokedCallback(back);
            }
        }
        HashMap<String, String> headers = new HashMap<>();
        headers.put("Referer", "https://www.bilibili.com/");
        headers.put("User-Agent", "Mozilla/5.0 LumaUI");
        video.setVideoURI(Uri.parse(url), headers);
    }

    private static native int takeImageRequest(int view);
    private static native boolean loadImage(int view, Bitmap image);
    private static native void safeInsets(int view, int left, int top, int right, int bottom);
    private static native int render(int view, Bitmap bitmap, float density);
    private static native boolean touch(int view, int phase, int id, float x, float y);
    private static native boolean playing(int view);
    private static native void audioRead(int view, short[] pcm);
    private static native void audioFailed(int view);
    private volatile Thread audio;
    private int handle;

    private void syncAudio() {
        if (!playing(handle)) {
            audio = null;
            return;
        }
        if (audio != null) return;
        final int view = handle;
        audio = new Thread(() -> {
            AudioTrack track = null;
            try {
                int size = AudioTrack.getMinBufferSize(32000, AudioFormat.CHANNEL_OUT_MONO,
                        AudioFormat.ENCODING_PCM_16BIT);
                track = new AudioTrack(AudioManager.STREAM_MUSIC, 32000, AudioFormat.CHANNEL_OUT_MONO,
                        AudioFormat.ENCODING_PCM_16BIT, Math.max(size, 4096), AudioTrack.MODE_STREAM);
                short[] pcm = new short[640];
                track.play();
                while (audio == Thread.currentThread() && playing(view)) {
                    audioRead(view, pcm);
                    if (track.write(pcm, 0, pcm.length) != pcm.length) throw new IllegalStateException();
                }
            } catch (RuntimeException error) {
                if (audio == Thread.currentThread()) audioFailed(view);
            } finally {
                if (track != null) track.release();
                Thread worker = Thread.currentThread();
                post(() -> {
                    if (audio == worker) { audio = null; invalidate(); }
                });
            }
        }, "Luma audio");
        audio.start();
    }
    private Bitmap pixels;
    private int background;
    Runnable chooseImage;
    Runnable capturePhoto;
    private final Runnable wake = this::invalidate;

    public LumaView(Context context) { super(context); VideoSession.init(context); }

    boolean setSampleImage(Bitmap image) {
        boolean ok = loadImage(handle, image);
        invalidate();
        return ok;
    }

    @Override protected void onAttachedToWindow() {
        super.onAttachedToWindow();
        switch (getContext().getPackageName()) {
            case "dev.luma.video": handle = createVideo(); break;
            case "dev.luma.moments": handle = createMoments(); break;
            case "dev.luma.desktop": handle = createDesktop(getContext().getFilesDir().getAbsolutePath()); break;
            default: handle = create();
        }
        requestApplyInsets();
    }

    @Override public WindowInsets onApplyWindowInsets(WindowInsets insets) {
        if (Build.VERSION.SDK_INT >= 30) {
            // Gesture insets include the full height of a hidden three-button bar.
            // Reserve only visible bars and the physical cutout.
            android.graphics.Insets safe = insets.getInsets(WindowInsets.Type.displayCutout()
                    | WindowInsets.Type.systemBars());
            safeInsets(handle, safe.left, safe.top, safe.right, safe.bottom);
        } else {
            int top = insets.getSystemWindowInsetTop();
            DisplayCutout cutout = Build.VERSION.SDK_INT >= 28 ? insets.getDisplayCutout() : null;
            if (cutout == null) {
                safeInsets(handle, 0, top, 0, 0);
            } else {
                safeInsets(handle, cutout.getSafeInsetLeft(), Math.max(top, cutout.getSafeInsetTop()),
                        cutout.getSafeInsetRight(), cutout.getSafeInsetBottom());
            }
        }
        invalidate();
        return insets;
    }

    void suspend() {
        setFullscreen(false);
        suspended = true;
        removePlayer();
        removeCallbacks(wake);
        audio = null;
        suspend(handle);
        pixels = null;
    }

    @Override protected void onDetachedFromWindow() {
        suspend();
        destroy(handle);
        handle = 0;
        super.onDetachedFromWindow();
    }

    @Override protected void onDraw(Canvas canvas) {
        int w = getWidth(), h = getHeight();
        if (handle == 0 || w <= 0 || h <= 0 || w > 16384 || h > 16384 || (long) w * h > 16777216) return;
        if (pixels == null || pixels.getWidth() != w || pixels.getHeight() != h) {
            pixels = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888);
        }
        reportVideo();
        int delay = render(handle, pixels, getResources().getDisplayMetrics().density);
        int surface = pixels.getPixel(0, 0);
        if (surface != background) {
            background = surface;
            boolean light = Color.red(surface) > 128;
            if (Build.VERSION.SDK_INT >= 30 && getWindowInsetsController() != null) {
                int bars = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS |
                           WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
                getWindowInsetsController().setSystemBarsAppearance(light ? bars : 0, bars);
            } else {
                int flags = SYSTEM_UI_FLAG_LIGHT_STATUS_BAR;
                if (Build.VERSION.SDK_INT >= 26) flags |= SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
                setSystemUiVisibility((getSystemUiVisibility() & ~flags) | (light ? flags : 0));
            }
        }
        canvas.drawBitmap(pixels, 0, 0, null);
        byte[] copy = takeCopy(handle);
        if (copy != null) {
            ClipboardManager clipboard = (ClipboardManager) getContext().getSystemService(Context.CLIPBOARD_SERVICE);
            if (clipboard != null) clipboard.setPrimaryClip(ClipData.newPlainText("Luma", new String(copy, StandardCharsets.UTF_8)));
        }
        syncAudio();
        suspended = false;
        if (player != null || fullscreen || videoTop(handle) > 0) post(this::syncPlayer);
        int request = takeImageRequest(handle);
        if ("dev.luma.desktop".equals(getContext().getPackageName())) {
            byte[] data = takeDesktopIntent(handle);
            if (data != null && getContext() instanceof MainActivity) {
                String target = new String(data, StandardCharsets.UTF_8);
                post(() -> {
                    if (target.startsWith("edit:")) {
                        android.widget.EditText edit = new android.widget.EditText(getContext());
                        edit.setText(target.substring(5));
                        edit.setSelection(edit.length());
                        new android.app.AlertDialog.Builder(getContext()).setView(edit)
                            .setNegativeButton("取消", null).setPositiveButton("完成", (dialog, which) -> {
                                commitText(handle, edit.getText().toString().getBytes(StandardCharsets.UTF_8));
                                invalidate();
                            }).show();
                    } else ((MainActivity) getContext()).launchTarget(target);
                });
            }
        }
        if (request == 1 && chooseImage != null) post(chooseImage);
        if (request == 2 && capturePhoto != null) post(capturePhoto);
        removeCallbacks(wake);
        if (delay == 0) postInvalidateOnAnimation();
        else if (delay > 0) postDelayed(wake, delay);
    }

    @Override public boolean onTouchEvent(MotionEvent e) {
        int phase;
        switch (e.getActionMasked()) {
            case MotionEvent.ACTION_DOWN: case MotionEvent.ACTION_POINTER_DOWN: phase = 0; break;
            case MotionEvent.ACTION_MOVE: phase = 1; break;
            case MotionEvent.ACTION_UP: case MotionEvent.ACTION_POINTER_UP: phase = 2; break;
            case MotionEvent.ACTION_CANCEL: phase = 3; break;
            default: return false;
        }
        boolean all = phase == 1 || phase == 3;
        int first = all ? 0 : e.getActionIndex();
        int end = all ? e.getPointerCount() : first + 1;
        for (int i = first; i < end; ++i) {
            if (touch(handle, phase, e.getPointerId(i), e.getX(i), e.getY(i))) {
                postInvalidateOnAnimation();
            }
        }
        return true;
    }
}
