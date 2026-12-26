package dev.luma.demo;

import android.app.Activity;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Color;
import android.net.Uri;
import android.widget.Toast;
import android.widget.FrameLayout;
import java.io.InputStream;
import java.io.IOException;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager.LayoutParams;

public final class MainActivity extends Activity {
    private LumaView surface;

    private boolean interactive;
    private final Runnable settle = () -> refresh(false);

    private void refresh(boolean active) {
        if (interactive == active) return;
        interactive = active;
        LayoutParams attrs = getWindow().getAttributes();
        attrs.preferredRefreshRate = active ? 120f : 0f;
        getWindow().setAttributes(attrs);
    }

    @Override public boolean dispatchTouchEvent(android.view.MotionEvent event) {
        if ("dev.luma.desktop".equals(getPackageName()) && event.getActionMasked() == android.view.MotionEvent.ACTION_MOVE) {
            refresh(true);
            surface.removeCallbacks(settle);
            surface.postDelayed(settle, 320);
        }
        return super.dispatchTouchEvent(event);
    }

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        Window window = getWindow();
        if (Build.VERSION.SDK_INT >= 30) window.setDecorFitsSystemWindows(false);
        if (Build.VERSION.SDK_INT >= 28) {
            LayoutParams attrs = window.getAttributes();
            attrs.layoutInDisplayCutoutMode = Build.VERSION.SDK_INT >= 30
                    ? LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
                    : LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
            window.setAttributes(attrs);
        }
        if (Build.VERSION.SDK_INT >= 29) {
            window.setStatusBarContrastEnforced(false);
            window.setNavigationBarContrastEnforced(false);
        }
        window.setStatusBarColor(Color.TRANSPARENT);
        window.setNavigationBarColor(Color.TRANSPARENT);
        surface = new LumaView(this);
        surface.capturePhoto = () -> {
            if (checkSelfPermission(android.Manifest.permission.CAMERA) == android.content.pm.PackageManager.PERMISSION_GRANTED) {
                CameraSheet.show(this, surface);
            } else {
                requestPermissions(new String[]{android.Manifest.permission.CAMERA}, 22);
            }
        };
        surface.chooseImage = () -> startActivityForResult(
                new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                        .setType("image/*"), 1);
        FrameLayout root = new FrameLayout(this);
        root.setBackgroundColor(Color.BLACK);
        root.addView(surface);
        setContentView(root);
        configureBars();
    }

    @Override public void onBackPressed() {
        if (!surface.backFromVideo()) super.onBackPressed();
    }

    @Override public void onRequestPermissionsResult(int code, String[] names, int[] grants) {
        super.onRequestPermissionsResult(code, names, grants);
        if (code == 22 && grants.length > 0 && grants[0] == android.content.pm.PackageManager.PERMISSION_GRANTED) {
            CameraSheet.show(this, surface);
        }
    }

    void launchTarget(String target) {
        if (!"audio".equals(target) && !"video".equals(target)) return;
        try {
            startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT)
                    .addCategory(Intent.CATEGORY_OPENABLE).setType(target + "/*"), 3);
        } catch (android.content.ActivityNotFoundException | SecurityException error) {
            Toast.makeText(this, "无法选择媒体", Toast.LENGTH_SHORT).show();
        }
    }

    @Override protected void onActivityResult(int code, int result, Intent data) {
        super.onActivityResult(code, result, data);
        if (code == 3 && result == RESULT_OK && data != null && data.getData() != null) {
            android.widget.VideoView player = new android.widget.VideoView(this);
            android.app.Dialog dialog = new android.app.Dialog(this);
            dialog.requestWindowFeature(Window.FEATURE_NO_TITLE);
            FrameLayout panel = new FrameLayout(this);
            panel.setBackgroundColor(Color.BLACK);
            panel.addView(player, new FrameLayout.LayoutParams(-1, -1, android.view.Gravity.CENTER));
            android.widget.Button close = new android.widget.Button(this);
            close.setText("关闭");
            close.setOnClickListener(v -> dialog.dismiss());
            panel.addView(close, new FrameLayout.LayoutParams(-2, -2, android.view.Gravity.END));
            dialog.setContentView(panel);
            dialog.setOnDismissListener(d -> player.stopPlayback());
            dialog.show();
            dialog.getWindow().setLayout(-1, (int)(getResources().getDisplayMetrics().heightPixels * .72));
            android.widget.MediaController controls = new android.widget.MediaController(this);
            player.setMediaController(controls);
            player.setVideoURI(data.getData());
            player.setOnPreparedListener(p -> { player.start(); controls.show(0); });
            return;
        }
        if (code != 1 || result != RESULT_OK || data == null || data.getData() == null) return;
        Uri uri = data.getData();
        new Thread(() -> {
            Bitmap image = decodeImage(uri);
            runOnUiThread(() -> {
                if (isDestroyed()) return;
                if (image == null || !surface.setSampleImage(image)) {
                    Toast.makeText(this, "无法读取图片", Toast.LENGTH_SHORT).show();
                }
                if (image != null) image.recycle();
            });
        }).start();
    }

    private Bitmap decodeImage(Uri uri) {
        BitmapFactory.Options opt = new BitmapFactory.Options();
        opt.inJustDecodeBounds = true;
        try {
            try (InputStream stream = getContentResolver().openInputStream(uri)) {
                BitmapFactory.decodeStream(stream, null, opt);
            }
            if (opt.outWidth < 1 || opt.outHeight < 1) return null;
            opt.inJustDecodeBounds = false;
            opt.inPreferredConfig = Bitmap.Config.ARGB_8888;
            opt.inSampleSize = 1;
            while ((long)(opt.outWidth / opt.inSampleSize) * (opt.outHeight / opt.inSampleSize) >
                    ("dev.luma.desktop".equals(getPackageName()) ? 2097152 : 8388608) ||
                    Math.max(opt.outWidth, opt.outHeight) / opt.inSampleSize > 16384)
                opt.inSampleSize *= 2;
            try (InputStream stream = getContentResolver().openInputStream(uri)) {
                return BitmapFactory.decodeStream(stream, null, opt);
            }
        } catch (IOException | RuntimeException error) {
            return null;
        }
    }

    private void configureBars() {
        if (Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController bars = getWindow().getInsetsController();
            if (bars == null) return;
            bars.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            bars.show(WindowInsets.Type.statusBars());
            bars.hide(WindowInsets.Type.navigationBars());
        } else {
            View decor = getWindow().getDecorView();
            decor.setSystemUiVisibility((decor.getSystemUiVisibility() & ~View.SYSTEM_UI_FLAG_FULLSCREEN)
                    | View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                    | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                    | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY);
        }
    }

    @Override public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (focused) configureBars();
    }

    @Override protected void onStop() {
        surface.suspend();
        super.onStop();
    }

    @Override protected void onStart() {
        super.onStart();
        surface.invalidate();
    }
}
