package dev.luma.demo;

import android.app.Activity;
import android.app.Dialog;
import android.graphics.Bitmap;
import android.graphics.SurfaceTexture;
import android.hardware.camera2.*;
import android.util.Size;
import android.view.*;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.Toast;
import java.util.Collections;

// Only the embedded preview is sampled. No photo leaves the app's library.
final class CameraSheet extends CameraDevice.StateCallback implements TextureView.SurfaceTextureListener {
    private final Dialog dialog;
    private final TextureView view;
    private final Activity host;
    private CameraDevice device;
    private Surface surface;

    static void show(Activity host, LumaView desk) {
        new CameraSheet(host, desk);
    }
    private CameraSheet(Activity activity, LumaView desk) {
        host = activity;
        dialog = new Dialog(host);
        dialog.requestWindowFeature(Window.FEATURE_NO_TITLE);
        FrameLayout panel = new FrameLayout(host);
        view = new TextureView(host);
        view.setSurfaceTextureListener(this);
        panel.addView(view);
        Button shutter = new Button(host);
        shutter.setText("拍照");
        shutter.setOnClickListener(v -> {
            if (device == null || !view.isAvailable()) return;
            float f = Math.min(1f, 1280f / Math.max(view.getWidth(), view.getHeight()));
            Bitmap image = view.getBitmap((int)(view.getWidth()*f), (int)(view.getHeight()*f));
            if (image == null) return;
            desk.setSampleImage(image);
            image.recycle();
            dialog.dismiss();
        });
        panel.addView(shutter, new FrameLayout.LayoutParams(-2, -2, Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL));
        dialog.setContentView(panel);
        dialog.setOnDismissListener(d -> release());
        dialog.show();
        android.util.DisplayMetrics dm = host.getResources().getDisplayMetrics();
        int w = (int)Math.min(dm.widthPixels * .91, dm.heightPixels * .60);
        dialog.getWindow().setLayout(w, w * 4 / 3);
    }
    @Override public void onSurfaceTextureAvailable(SurfaceTexture texture, int w, int h) {
        CameraManager manager = host.getSystemService(CameraManager.class);
        try {
            for (String id : manager.getCameraIdList()) {
                CameraCharacteristics info = manager.getCameraCharacteristics(id);
                Size[] sizes = info.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP)
                        .getOutputSizes(SurfaceTexture.class);
                if (sizes == null || sizes.length == 0) continue;
                Size best = sizes[0];
                for (Size size : sizes) {
                    if (size.getWidth() <= 1280 && size.getWidth()*3 == size.getHeight()*4) {
                        best = size;
                        break;
                    }
                }
                texture.setDefaultBufferSize(best.getWidth(), best.getHeight());
                surface = new Surface(texture);
                manager.openCamera(id, this, null);
                return;
            }
        } catch (CameraAccessException | RuntimeException ignored) {}
        unavailable();
    }
    @Override public void onOpened(CameraDevice camera) {
        if (surface == null || !dialog.isShowing()) { camera.close(); return; }
        device = camera;
        try {
            CaptureRequest.Builder builder = camera.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW);
            builder.addTarget(surface);
            camera.createCaptureSession(Collections.singletonList(surface), new CameraCaptureSession.StateCallback() {
                @Override public void onConfigured(CameraCaptureSession session) {
                    if (device != camera) { session.close(); return; }
                    try { session.setRepeatingRequest(builder.build(), null, null); }
                    catch (CameraAccessException | RuntimeException e) { unavailable(); }
                }
                @Override public void onConfigureFailed(CameraCaptureSession session) { unavailable(); }
            }, null);
        } catch (CameraAccessException | RuntimeException e) { unavailable(); }
    }
    private void unavailable() {
        if (dialog.isShowing()) {
            dialog.dismiss();
            Toast.makeText(host, "镜头暂时不可用", Toast.LENGTH_SHORT).show();
        }
    }
    private void release() {
        if (device != null) { device.close(); device = null; }
        if (surface != null) { surface.release(); surface = null; }
    }
    @Override public void onDisconnected(CameraDevice camera) { camera.close(); unavailable(); }
    @Override public void onError(CameraDevice camera, int code) { onDisconnected(camera); }
    @Override public boolean onSurfaceTextureDestroyed(SurfaceTexture t) { release(); return true; }
    @Override public void onSurfaceTextureSizeChanged(SurfaceTexture t, int w, int h) {}
    @Override public void onSurfaceTextureUpdated(SurfaceTexture t) {}
}
