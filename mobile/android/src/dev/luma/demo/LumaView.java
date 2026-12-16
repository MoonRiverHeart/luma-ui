package dev.luma.demo;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.os.Build;
import android.view.WindowInsetsController;
import android.view.MotionEvent;
import android.view.View;

public final class LumaView extends View {
    static { System.loadLibrary("luma"); }
    private static native int create();
    private static native void destroy(int view);
    private static native void suspend(int view);
    private static native int render(int view, Bitmap bitmap, float density);
    private static native boolean touch(int view, int phase, int id, float x, float y);
    private int handle;
    private Bitmap pixels;
    private int background;
    private final Runnable wake = this::invalidate;

    public LumaView(Context context) { super(context); }

    @Override protected void onAttachedToWindow() {
        super.onAttachedToWindow();
        handle = create();
    }

    void suspend() {
        removeCallbacks(wake);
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
        int delay = render(handle, pixels, getResources().getDisplayMetrics().density);
        int surface = pixels.getPixel(0, 0);
        if (surface != background) {
            background = surface;
            if (getParent() instanceof View) ((View) getParent()).setBackgroundColor(surface);
            boolean light = Color.red(surface) > 128;
            if (Build.VERSION.SDK_INT >= 30 && getWindowInsetsController() != null) {
                int bars = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS |
                           WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
                getWindowInsetsController().setSystemBarsAppearance(light ? bars : 0, bars);
            } else {
                setSystemUiVisibility(light ? SYSTEM_UI_FLAG_LIGHT_STATUS_BAR : 0);
            }
        }
        canvas.drawBitmap(pixels, 0, 0, null);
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
